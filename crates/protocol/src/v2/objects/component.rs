use std::collections::HashMap;

use protocol_macros::define_packet;
use uuid::Uuid;

use crate::{
	codec::BitOptionVec,
	id_dispatch,
	v2::{
		interaction::InteractionType,
		setup::PlayerSkin,
		BlockMount,
		ColorLight,
		EntityEffectUpdate,
		EntityStatUpdate,
		ItemWithAllMetadata,
		Model,
		ModelTransform,
		MountController,
		MovementStates,
		Vector3f,
	},
};

id_dispatch! {
	ComponentUpdate {
		0 => NameplateUpdate,
		1 => UIComponentsUpdate,
		2 => CombatTextUpdate,
		3 => ModelUpdate,
		4 => PlayerSkinUpdate,
		5 => ItemUpdate,
		6 => BlockUpdate,
		7 => EquipmentUpdate,
		8 => EntityStatsUpdate,
		9 => TransformUpdate,
		10 => MovementStatesUpdate,
		11 => EntityEffectsUpdate,
		12 => InteractionsUpdate,
		13 => DynamicLightUpdate,
		14 => InteractableUpdate,
		15 => IntangibleUpdate,
		16 => InvulnerableUpdate,
		17 => RespondToHitUpdate,
		18 => HitboxCollisionUpdate,
		19 => RepulsionUpdate,
		20 => PredictionUpdate,
		21 => AudioUpdate,
		22 => MountedUpdate,
		23 => NewSpawnUpdate,
		24 => ActiveAnimationsUpdate,
		25 => PropUpdate,
	}
}

define_packet! {
	NameplateUpdate {
		variable {
			opt(1) text: String,
		}
	}
}

define_packet! {
	UIComponentsUpdate {
		variable {
			required components: Vec<i32>,
		}
	}
}

define_packet! {
	CombatTextUpdate {
		fixed {
			required hit_angle_deg: f32,
		}
		variable {
			required text: String
		}
	}
}

define_packet! {
	ModelUpdate {
		fixed {
			required entity_scale: f32
		}
		variable {
			opt(1) model: Model,
		}
	}
}

define_packet! {
	PlayerSkinUpdate {
		variable {
			opt(1) skin: PlayerSkin,
		}
	}
}

define_packet! {
	ItemUpdate {
		fixed {
			required entity_scale: f32
		}
		variable {
			opt(1) item: ItemWithAllMetadata,
		}
	}
}

define_packet! {
	BlockUpdate {
		fixed {
			required block_id: i32,
			required entity_scale: f32
		}
	}
}

define_packet! {
	EquipmentUpdate {
		variable {
			opt(1) armor_ids: Vec<String>,
			opt(2) right_hand_item_id: String,
			opt(4) left_hand_item_id: String,
		}
	}
}

define_packet! {
	EntityStatsUpdate {
		variable {
			required entity_stat_updates: HashMap<i32, Vec<EntityStatUpdate>>,
		}
	}
}

define_packet! {
	TransformUpdate {
		transform: ModelTransform,
	}
}

define_packet! {
	MovementStatesUpdate {
		movement_states: MovementStates,
	}
}

define_packet! {
	EntityEffectsUpdate {
		variable {
			required entity_effect_updates: Vec<EntityEffectUpdate>,
		}
	}
}

define_packet! {
	InteractionsUpdate {
		variable {
			required interactions: HashMap<InteractionType, i32>,
			opt(1) interaction_hint: String,
		}
	}
}

define_packet! {
	DynamicLightUpdate {
		dynamic_light: ColorLight,
	}
}

define_packet! {
	InteractableUpdate {
		variable {
			opt(1) interaction_hint: String
		}
	}
}

define_packet! { IntangibleUpdate }
define_packet! { InvulnerableUpdate }
define_packet! { RespondToHitUpdate }

define_packet! {
	HitboxCollisionUpdate {
		hitbox_collision_config_index: i32,
	}
}

define_packet! {
	RepulsionUpdate {
		repulsion_config_index: i32,
	}
}

define_packet! {
	PredictionUpdate {
		prediction_id: Uuid,
	}
}

define_packet! {
	AudioUpdate {
		variable {
			required sound_event_ids: Vec<i32>,
		}
	}
}

define_packet! {
	MountedUpdate {
		fixed {
			required mounted_to_entity: i32,
			opt(1) attachment_offset: Vector3f,
			required mount_controller: MountController,
			opt(2) block: BlockMount,
		}
	}
}

define_packet! { NewSpawnUpdate }

define_packet! {
	ActiveAnimationsUpdate {
		variable {
			required active_animations: BitOptionVec<String>,
		}
	}
}

define_packet! { PropUpdate }
