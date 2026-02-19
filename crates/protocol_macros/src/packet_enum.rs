use proc_macro2::{Ident, TokenStream};
use quote::{
	quote,
	ToTokens,
};
use syn::{
	braced,
	bracketed,
	parse::{
		Parse,
		ParseStream,
	},
	ExprPath,
	LitInt,
	Token,
};

mod kw {
	use syn::custom_keyword;

	custom_keyword!(direction);
	custom_keyword!(c2s);
	custom_keyword!(s2c);

	custom_keyword!(channel);
	custom_keyword!(chunks);
	custom_keyword!(world_map);

	custom_keyword!(compressed);
}

// These 2 enums could perhaps be deduplicated somehow?
// There's a circular dependency issue if we depend on `protocol` here,
// but I also don't want to create a new crate just for these two.
#[derive(Default)]
enum PacketDirection {
	#[default]
	Both,
	ClientToServer,
	ServerToClient,
}

#[derive(Default)]
enum NetworkChannel {
	#[default]
	Default,
	Chunks,
	WorldMap,
}

pub struct PacketEnumDefinition {
	entries: Vec<Packet>,
}

struct Packet {
	path: ExprPath,
	entry: PacketEntry,
}

struct PacketEntry {
	id: u32,
	name: Ident,
	compressed: bool,
	direction: PacketDirection,
	channel: NetworkChannel,
}

impl Parse for PacketEnumDefinition {
	fn parse(input: ParseStream) -> syn::Result<Self> {
		let mut entries = Vec::new();
		while !input.is_empty() {
			let path: ExprPath = input.parse()?;
			let content;
			braced!(content in input);
			let iter = content.parse_terminated(PacketEntry::parse, Token![,])?.into_iter();
			for entry in iter {
				entries.push(Packet { path: path.clone(), entry });
			}
		}

		Ok(PacketEnumDefinition { entries })
	}
}
// id => name { dir: c2s | s2c, channel: chunks | world_map }? [compressed]?
impl Parse for PacketEntry {
	fn parse(input: ParseStream) -> syn::Result<Self> {
		let id_expr: LitInt = input.parse()?;
		let id = id_expr.base10_parse()?;
		let _: Token![=>] = input.parse()?;
		let name = input.parse::<Ident>()?;
		let (direction, channel) = if input.peek(syn::token::Brace) {
			let content;
			braced!(content in input);

			let mut direction = None;
			let mut channel = None;
			while !content.is_empty() {
				if content.peek(kw::channel) {
					if channel.is_some() {
						return Err(syn::Error::new(content.span(), "Duplicate channel declaration"));
					}
					channel = Some(content.parse()?);
					if content.peek(Token![,]) {
						let _: Token![,] = content.parse()?;
					}
				} else if content.peek(kw::direction) {
					if direction.is_some() {
						return Err(syn::Error::new(content.span(), "Duplicate direction declaration"));
					}
					direction = Some(content.parse()?);
					if content.peek(Token![,]) {
						let _: Token![,] = content.parse()?;
					}
				}
			}
			if direction.is_none() && channel.is_none() {
				// The {} block is optional, but if it's there it must have something inside
				return Err(syn::Error::new(content.span(), "Missing direction or channel declaration"));
			}
			(direction.unwrap_or_default(), channel.unwrap_or_default())
		} else {
			(PacketDirection::default(), NetworkChannel::default())
		};

		let compressed = if input.peek(syn::token::Bracket) {
			let content;
			bracketed!(content in input);
			let _: kw::compressed = content.parse()?;
			true
		} else {
			false
		};

		Ok(PacketEntry {
			id,
			name,
			compressed,
			direction,
			channel,
		})
	}
}

impl Parse for NetworkChannel {
	fn parse(input: ParseStream) -> syn::Result<Self> {
		let _: kw::channel = input.parse()?;
		let _: Token![:] = input.parse()?;
		if input.peek(kw::chunks) {
			let _: kw::chunks = input.parse()?;
			Ok(NetworkChannel::Chunks)
		} else if input.peek(kw::world_map) {
			let _: kw::world_map = input.parse()?;
			Ok(NetworkChannel::WorldMap)
		} else {
			Err(syn::Error::new(input.span(), "Invalid channel name"))
		}
	}
}

impl Parse for PacketDirection {
	fn parse(input: ParseStream) -> syn::Result<Self> {
		let _: kw::direction = input.parse()?;
		let _: Token![:] = input.parse()?;
		if input.peek(kw::c2s) {
			let _: kw::c2s = input.parse()?;
			Ok(PacketDirection::ClientToServer)
		} else if input.peek(kw::s2c) {
			let _: kw::s2c = input.parse()?;
			Ok(PacketDirection::ServerToClient)
		} else {
			Err(syn::Error::new(input.span(), "Invalid direction"))
		}
	}
}

impl ToTokens for PacketEnumDefinition {
	fn to_tokens(&self, tokens: &mut TokenStream) {
		let enum_def = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			let path_iter = self.entries.iter().map(|e| &e.path);
			quote! {
				#[derive(Debug, Clone)]
				pub enum Packet {
					#(#name_iter(#path_iter::#name_iter),)*
					Unknown(u32, bytes::Bytes)
				}
			}
		};
		let id = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			let id_iter = self.entries.iter().map(|e| e.entry.id);
			quote! {
				pub const fn id(&self) -> u32 {
					match self {
						#(Packet::#name_iter(_) => #id_iter,)*
						Packet::Unknown(id, _) => *id
					}
				}
			}
		};
		let direction = {
			let c2s = self.entries.iter().filter(|e| matches!(e.entry.direction, PacketDirection::ClientToServer)).map(|e| &e.entry.name);
			let s2c = self.entries.iter().filter(|e| matches!(e.entry.direction, PacketDirection::ServerToClient)).map(|e| &e.entry.name);
			quote! {
				pub const fn direction(&self) -> PacketDirection {
					match self {
						#(Packet::#c2s(_) => PacketDirection::ClientToServer,)*
						#(Packet::#s2c(_) => PacketDirection::ServerToClient,)*
						_ => PacketDirection::Both
					}
				}
			}
		};
		let channel = {
			let chunks = self.entries.iter().filter(|e| matches!(e.entry.channel, NetworkChannel::Chunks)).map(|e| &e.entry.name);
			let world_map = self.entries.iter().filter(|e| matches!(e.entry.channel, NetworkChannel::WorldMap)).map(|e| &e.entry.name);
			quote! {
				pub const fn channel(&self) -> NetworkChannel {
					match self {
						#(Packet::#chunks(_) => NetworkChannel::Chunks,)*
						#(Packet::#world_map(_) => NetworkChannel::WorldMap,)*
						_ => NetworkChannel::Default
					}
				}
			}
		};
		let channel_for_id = {
			let chunks = self.entries.iter().filter(|e| matches!(e.entry.channel, NetworkChannel::Chunks)).map(|e| e.entry.id);
			let world_map = self.entries.iter().filter(|e| matches!(e.entry.channel, NetworkChannel::WorldMap)).map(|e| e.entry.id);
			quote! {
				pub const fn channel_for_id(id: u32) -> NetworkChannel {
					match id {
						#(#chunks => NetworkChannel::Chunks,)*
						#(#world_map => NetworkChannel::WorldMap,)*
						_ => NetworkChannel::Default
					}
				}
			}
		};
		let is_compressed = {
			let name_iter = self.entries.iter().filter(|e| e.entry.compressed).map(|e| &e.entry.name);
			quote! {
				pub const fn is_compressed(&self) -> bool {
					match self {
						#(Packet::#name_iter(_) => true,)*
						_ => false
					}
				}
			}
		};
		let is_id_compressed = {
			let id_iter = self.entries.iter().filter(|e| e.entry.compressed).map(|e| e.entry.id);
			quote! {
				pub const fn is_id_compressed(id: u32) -> bool {
					match id {
						#(#id_iter => true,)*
						_ => false
					}
				}
			}
		};
		let encode = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			quote! {
				pub fn encode(&self, buf: &mut bytes::BytesMut) -> PacketResult<()> {
					match self {
						#(Packet::#name_iter(pkt) => pkt.encode(buf)?,)*
						Packet::Unknown(_, data) => buf.extend_from_slice(data),
					}
					Ok(())
				}
			}
		};
		let decode = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			let id_iter = self.entries.iter().map(|e| e.entry.id);
			let path_iter = self.entries.iter().map(|e| &e.path);
			quote! {
				pub fn decode(id: u32, buf: &mut impl Buf) -> PacketResult<Self> {
					match id {
						#(
							#id_iter => {
								let pkt = #path_iter::#name_iter::decode(buf)?;
								Ok(Packet::#name_iter(pkt))
							}
						)*
						_ => {
							Ok(Packet::Unknown(id, buf.copy_to_bytes(buf.remaining())))
						}
					}
				}
			}
		};
		let from_impls = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			let path_iter = self.entries.iter().map(|e| &e.path);
			quote! {
				#(
					impl From<#path_iter::#name_iter> for Packet {
						fn from(p: #path_iter::#name_iter) -> Self {
							Packet::#name_iter(p)
						}
					}
				)*
			}
		};

		let packet_size_report = {
			let name_iter = self.entries.iter().map(|e| &e.entry.name);
			let path_iter = self.entries.iter().map(|e| &e.path);
			quote! {
				#[cfg(test)]
				mod __packet_size_report {
					use super::*;

					#[test]
					fn print_packet_variant_sizes() {
						let mut sizes: Vec<(&'static str, usize)> = vec![
							#(
								(
									stringify!(#name_iter),
									core::mem::size_of::<#path_iter::#name_iter>(),
								),
							)*
							("Unknown(u32, Bytes)", core::mem::size_of::<(u32, bytes::Bytes)>()),
						];

						// Biggest first
						sizes.sort_by_key(|&(_, s)| core::cmp::Reverse(s));

						eprintln!("Packet size: {} bytes", core::mem::size_of::<Packet>());
						eprintln!("Packet alignment: {} bytes", core::mem::align_of::<Packet>());
						eprintln!("--- variant payload sizes ---");
						for (name, sz) in sizes {
							eprintln!("{:>32}: {:>6} bytes", name, sz);
						}
					}
				}
			}
		};

		let body = quote! {
			#enum_def
			impl Packet {
				#id
				#direction
				#channel
				#channel_for_id
				#is_compressed
				#is_id_compressed
				#encode
				#decode
			}
			#from_impls
			#packet_size_report
		};
		tokens.extend(body)
	}
}
