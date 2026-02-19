use std::collections::HashMap;

use bytes::Buf;
use protocol_macros::define_packet;
use uuid::Uuid;

use crate::{
	id_dispatch,
	v2::{
		Color,
		FormattedMessage,
		Transform,
	},
};

define_packet! { BiomeData {
	fixed {
		required zone_id: i32,
		required biome_color: i32
	}
	variable {
		opt(1) zone_name: String,
		opt(2) biome_name: String
	}
} }
define_packet! { ClearWorldMap }
define_packet! { ContextMenuItem {
	variable {
		required name: String,
		required command: String
	}
} }
define_packet! {
	CreateUserMarker {
		fixed {
			required x: f32,
			required z: f32,
			opt(1) tint_color: Color
		}
		variable {
			opt(2) name: String,
			opt(4) marker_image: String,
		}
	}
}
define_packet! { MapChunk {
	fixed {
		required chunk_x: i32,
		required chunk_z: i32,
	}
	variable {
		opt(1) image: MapImage
	}
} }
define_packet! { MapImage {
	fixed {
		required width: i32,
		required height: i32,
	}
	variable {
		opt(1) data: Vec<i32>
	}
} }
define_packet! { MapMarker {
	fixed {
		required transform: Transform
	}
	variable {
		required id: String,
		opt(1) name: FormattedMessage,
		opt(2) custom_name: String,
		required marker_image: String,
		opt(4) context_menu_items: Vec<ContextMenuItem>,
		opt(8) components: Vec<MapMarkerComponent>
	}
} }

id_dispatch! {
	MapMarkerComponent {
			0 => PlayerMarkerComponent,
			1 => PlacedByMarkerComponent,
			2 => HeightDeltaIconComponent,
			3 => TintComponent,
	}
}

define_packet! {
	PlayerMarkerComponent {
		player_id: Uuid
	}
}

define_packet! {
	PlacedByMarkerComponent {
		fixed {
			required player_id: Uuid,
		}
		variable {
			required name: FormattedMessage,
		}
	}
}

define_packet! {
	HeightDeltaIconComponent {
		fixed {
			required up_delta: i32,
			required down_delta: i32,
		}
		variable {
			opt(1) up_image: String,
			opt(2) down_image: String,
		}
	}
}

define_packet! {
	TintComponent {
		color: Color
	}
}

define_packet! { TeleportToWorldMapMarker {
	variable {
		opt(1) marker_id: String
	}
} }
define_packet! { TeleportToWorldMapPosition { position_x: f32, position_y: f32 } }
define_packet! { UpdateWorldMap {
	variable {
		opt(1) chunks: Vec<MapChunk>,
		opt(2) added_markers: Vec<MapMarker>,
		opt(4) removed_markers: Vec<String>
	}
} }
define_packet! { UpdateWorldMapSettings {
	fixed {
		required enabled: bool,
		required allow_teleport_to_coordinates: bool,
		required allow_teleport_to_markers: bool,
		required allow_show_on_map: bool,
		required allow_compass_tracking_toggle: bool,
		required allow_creating_map_markers: bool,
		required allow_removing_other_players_markers: bool,
		required default_scale: f32,
		required min_scale: f32,
		required max_scale: f32,
	}
	variable {
		opt(1) biome_data_map: HashMap<i16, BiomeData>
	}
} }
define_packet! { UpdateWorldMapVisible { visible: bool } }
