use std::sync::Arc;

use anyhow::{
	anyhow,
	bail,
	Result,
};
use bytes::{
	Buf,
	BufMut,
	Bytes,
	BytesMut,
};
use common_assets::{
	CommonAsset,
	CommonAssetStore,
};
use protocol::{
	v2,
	v2::{
		auth::{
			AuthGrant,
			ConnectAccept,
			ServerAuthToken,
		},
		connection::{
			Disconnect,
			DisconnectType,
		},
		setup::{
			AssetFinalize,
			AssetInitialize,
			AssetPart,
			RequestAssets,
			WorldLoadFinished,
			WorldLoadProgress,
			WorldSettings,
		},
		Packet,
	},
};
use quinn::{
	Connection,
	RecvStream,
	SendStream,
};
use tokio::io::AsyncReadExt;
use tracing::{
	error,
	info,
	trace,
	warn,
};
use uuid::Uuid;

use crate::auth::ServerAuthManager;

pub struct PlayerConnection {
	conn: Connection,
	send: SendStream,
	recv: RecvStream,
	auth: Arc<ServerAuthManager>,
	common_assets: Arc<CommonAssetStore>,
	pub username: String,
	pub uuid: Uuid,
}

impl PlayerConnection {
	pub fn new(conn: Connection, send: SendStream, recv: RecvStream, auth: Arc<ServerAuthManager>, common_assets: Arc<CommonAssetStore>) -> Self {
		Self {
			conn,
			send,
			recv,
			auth,
			common_assets,
			username: String::new(),
			uuid: Uuid::nil(),
		}
	}

	pub async fn run(mut self) -> Result<()> {
		info!("New connection from {}", self.conn.remote_address());

		let connect = match self.read_packet().await {
			Ok(Packet::Connect(payload)) => payload,
			Ok(packet) => {
				self.kick("Expected Connect Packet").await?;
				bail!("Protocol Error: Expected Connect(0), got {}", packet.id());
			}
			Err(e) => {
				error!("Error reading Connect packet: {}", e);
				self.kick("Internal Error").await?;
				return Err(e);
			}
		};

		if connect.protocol_crc != v2::PROTOCOL_CRC {
			warn!(
				"Client {} has incompatible protocol CRC: expected {:08X}, got {:08X}",
				connect.username,
				v2::PROTOCOL_CRC,
				connect.protocol_crc
			);
			self.kick("Incompatible Client Version").await?;
			return Err(anyhow!("Incompatible protocol CRC"));
		}

		if connect.protocol_build_number != v2::PROTOCOL_BUILD_NUMBER {
			warn!(
				"Client {} has incompatible protocol build number: expected {}, got {}",
				connect.username,
				v2::PROTOCOL_BUILD_NUMBER,
				connect.protocol_build_number
			);
			self.kick("Incompatible Client Version").await?;
			return Err(anyhow!("Incompatible protocol build number"));
		}

		if connect.referral_data.is_some() {
			if let Some(host_addr) = connect.referral_source {
				if host_addr.host.is_empty() {
					warn!("Client {} sent referral data with empty referral source", connect.username);
					self.kick("Referral source address is invalid").await?;
					return Err(anyhow!("Invalid referral data"));
				}
			} else {
				warn!("Client {} sent referral data without referral source", connect.username);
				self.kick("Referral connections must include source server address").await?;
				return Err(anyhow!("Invalid referral data"));
			};
		}

		self.username = connect.username.to_string();
		self.uuid = connect.uuid;
		info!("Login Request: {} ({})", self.username, self.uuid);

		if let Some(token) = connect.identity_token {
			if let Err(e) = self.perform_online_auth(&token).await {
				error!("Auth failed for {}: {}", self.username, e);
				self.kick("Authentication Failed").await?;
				return Err(e);
			}
		} else {
			info!("Player {} connecting without token (Offline Mode)", self.username);
			self.send_packet(ConnectAccept { password_challenge: None }).await?;
		}

		info!("Player {} authenticated.", self.username);

		self.run_setup().await?;

		while let Ok(_) = self.read_packet().await {}

		Ok(())
	}

	async fn perform_online_auth(&mut self, player_token: &str) -> Result<()> {
		let server_session = self.auth.get_session_token().await.ok_or(anyhow!("Server not logged in (Offline)"))?;

		let server_id = self.auth.get_server_id().await;
		let server_identity = self.auth.get_identity_token().await;

		let auth_grant_str = self.auth.get_api().request_auth_grant(player_token, &server_session, &server_id).await?;

		self.send_packet(AuthGrant {
			auth_grant: Some(auth_grant_str.into()),
			server_identity: server_identity.map(|str| str.into()),
		})
		.await?;

		let auth_response = match self.read_packet().await {
			Ok(Packet::AuthToken(payload)) => payload,
			Ok(packet) => bail!("Protocol Error: Expected AuthToken(10), got {}", packet.id()),
			Err(e) => bail!("Error reading AuthToken packet: {}", e),
		};

		let server_grant = auth_response.server_grant.ok_or(anyhow!("Client missing server grant"))?;

		let fingerprint = self.auth.get_cert_fingerprint();

		let access_token = self.auth.get_api().exchange_grant(&server_grant, fingerprint, &server_session).await?;

		self.send_packet(ServerAuthToken {
			server_access_token: Some(access_token.into()),
			password_challenge: None,
		})
		.await?;

		Ok(())
	}

	async fn run_setup(&mut self) -> Result<()> {
		let required_assets = self.common_assets.required_assets();

		self.send_packet(WorldSettings {
			world_height: 320,
			required_assets: Some(required_assets),
		})
		.await?;

		self.wait_for_assets_request().await?;
		self.send_packet(WorldLoadFinished {}).await?;

		Ok(())
	}

	async fn wait_for_assets_request(&mut self) -> Result<()> {
		loop {
			match self.read_packet().await? {
				Packet::RequestAssets(packet) => {
					self.handle_request_assets(packet).await?;
					return Ok(());
				}
				Packet::ViewRadius(_) | Packet::PlayerOptions(_) => {}
				Packet::Disconnect(_) => return Ok(()),
				packet => {
					warn!("Unexpected setup packet {} from {}", packet.id(), self.username);
				}
			}
		}
	}

	async fn handle_request_assets(&mut self, packet: RequestAssets) -> Result<()> {
		let requested = packet.assets.unwrap_or_else(|| self.common_assets.required_assets());

		for asset in requested {
			let hash = asset.hash.to_string().to_lowercase();
			let Some(common_asset) = self.common_assets.get_by_hash(&hash) else {
				warn!("Requested unknown common asset {} ({}).", asset.name, hash);
				continue;
			};
			let (asset_proto, bytes) = {
				let proto = common_asset.to_protocol();
				let bytes = common_asset.load_bytes()?;
				(proto, bytes)
			};
			self.send_common_asset_bytes(asset_proto, bytes).await?; // Assets are sent sequentially, so we can't parallelize this
		}

		Ok(())
	}

	async fn send_common_asset_bytes(&mut self, asset: v2::Asset, bytes: Bytes) -> Result<()> {
		const MAX_FRAME: usize = 2_621_440;

		let total_len = i32::try_from(bytes.len()).unwrap_or(i32::MAX);

		self.send_packet(AssetInitialize { size: total_len, asset }).await?;

		let mut sent = 0;
		let total = bytes.len();
		for chunk in bytes.chunks(MAX_FRAME) {
			self.send_packet(AssetPart {
				part: Some(Bytes::copy_from_slice(chunk)),
			})
			.await?;
			sent += chunk.len();
			if total > 0 {
				let percent = ((sent as f32 / total as f32) * 100.0).round() as i32;
				self.send_packet(WorldLoadProgress {
					percent_complete: percent,
					percent_complete_subitem: 0,
					message: None,
				})
				.await?;
			}
		}

		self.send_packet(AssetFinalize).await?;
		Ok(())
	}

	// --- I/O Helpers ---

	async fn send_packet(&mut self, packet: impl Into<Packet>) -> Result<()> {
		let packet: Packet = packet.into();
		let mut payload = BytesMut::new();
		packet.encode(&mut payload)?;

		let payload = if packet.is_compressed() && !payload.is_empty() {
			let compressed = zstd::bulk::compress(&payload, 3)?;
			Bytes::from(compressed)
		} else {
			payload.freeze()
		};

		let mut header = BytesMut::new();
		let len = payload.len() as i32;
		let id = packet.id();
		trace!("Sending packet (id={}, {} bytes)", id, len);
		header.put_i32_le(len);
		header.put_u32_le(id);

		self.send.write_all(&header).await?;
		self.send.write_all(&payload).await?;
		Ok(())
	}

	async fn kick(&mut self, reason: &str) -> Result<()> {
		let _ = self
			.send_packet(Disconnect {
				reason: Some(reason.to_string()),
				disconnect_type: DisconnectType::Disconnect,
			})
			.await;
		self.conn.close(0u32.into(), b"Kicked");
		Ok(())
	}

	async fn read_packet(&mut self) -> Result<Packet> {
		let len = self.recv.read_i32_le().await? as usize;
		let id = self.recv.read_u32_le().await?;
		trace!("Receiving packet id={} ({} bytes)", id, len);

		if len > 1677721600 {
			bail!("Invalid Packet Length: {}", len);
		}

		let mut buf = BytesMut::zeroed(len); // This can't be just `with_capacity` because its length would be 0, which is what's used in read_exact. That means 0 bytes will be read.
		self.recv.read_exact(&mut buf).await?;

		let is_compressed = Packet::is_id_compressed(id);

		let mut final_data = if is_compressed && !buf.is_empty() {
			let mut writer = BytesMut::with_capacity(buf.len() + 1024).writer();
			zstd::stream::copy_decode(buf.reader(), &mut writer)?;
			writer.into_inner().freeze()
		} else {
			buf.freeze()
		};

		let packet = Packet::decode(id, &mut final_data)?;
		trace!("Received packet {}", packet.id());

		Ok(packet)
	}
}
