//! What the game's class, module and palette names stand for. The names shown are ours: the files only hold
//! module names like base_noodle_002. In every table the first match counts.
use crate::model::{DoorNeed, PlaceKind};

/// enemies come out of these, nobody gets in
pub const CLOSET: &str = r"SpawnC";
/// classes that are doors
pub const DOOR: &str = r"^Door|_Door_|DoorDefault|Airlock_L|Grating_Door|ElevatorDoor|Hab_Door";
/// and those that only sound like one
pub const NODOOR: &str = r"Audio|Light|navlink|Panel|Reader$";
/// what a door needs
pub const NEED: &[(&str, DoorNeed)] = &[
    (r"key_blue|Level_1\b|Vault_00", DoorNeed::Blue),
    (r"key_red|Level_2\b|supervisor", DoorNeed::Red),
    (r"key_yellow", DoorNeed::Yellow),
    (r"fuse|Door_Relay|DoubleFuse", DoorNeed::Fuse),
    (r"DoubleTimer|ServerRack_Gate", DoorNeed::Timer),
    (r"ChipReader|LoadoutScanner|Keypad", DoorNeed::Key),
];
/// module or room name: the name of the room
pub const ROOM: &[(&str, &str)] = &[
    (r"noodle", "Noodle bar"),
    (r"foodc", "Food court"),
    (r"blackmarket", "Black market"),
    (r"refin_view|rstop_view|base_view", "Viewing deck"),
    (r"refin_uni|refinery", "Refinery"),
    (r"clinic_uni|clinic_lobby", "Clinic"),
    (r"pod_\d+_\w*shop", "Shop"),
    (r"rstop_pod|base_pod", "Habs"),
    (r"shipweapon", "Ship weapon shop"),
    (r"(rstop|base)_bar_", "Bar"),
    (r"admin", "Admin office"),
    (r"sideroom_medical|medroom", "Medical room"),
    (r"sideroom_office", "Office"),
    (r"sideroom_security", "Security room"),
    (r"sideroom_utility", "Utility room"),
    (r"power_core_tunnel", "Core tunnel"),
    (r"power_hub", "Cooling hub"),
    (r"power_core", "Power core"),
    (r"lab_gravity", "Gravity lab"),
    (r"lab_creature", "Creature lab"),
    (r"lab_ship", "Ship lab"),
    (r"lab_hub", "Lab hub"),
    (r"transit_lobby_001|transit_lobby$", "Lobby"),
    (r"ops_hackterminal", "Main terminal"),
    (r"system_ops_", "Operations"),
    (r"system_store", "Storage"),
    (r"system_hub", "Hub"),
    (r"TopFloor_Room", "Entrance hall"),
];
/// class, name and palette of an object: its kind and name
pub const PLACE: &[(&str, PlaceKind, &str)] = &[
    (
        r"PrintCooldown.*(Level02|key_red)",
        PlaceKind::CardRed,
        "Red card printer",
    ),
    (
        r"PrintCooldown.*(Level01|key_blue)",
        PlaceKind::CardBlue,
        "Blue card printer",
    ),
    (r"PrintCooldown_Blade", PlaceKind::Board, "Compboard"),
    (r"ItemSpawner_Fuse", PlaceKind::Fuse, "Fuse"),
    (r"GPI_Relay", PlaceKind::Fusebox, "Fuse box"),
    (r"^Safe_Keypad", PlaceKind::Safe, "Safe"),
    (r"Deadbolt", PlaceKind::Safe, "Locked crate"),
    (r"Weapon_Rack_storage", PlaceKind::Loot, "Weapon rack"),
    (
        r"DH_MainDataTerminal|MainDataTerminal",
        PlaceKind::Terminal,
        "Main data terminal",
    ),
    (r"DH_DataServer", PlaceKind::Server, "Data server"),
    (
        r"Consignment_Kiosk",
        PlaceKind::Terminal,
        "Delivery terminal",
    ),
    (
        r"Delving_Download_EnergyCore",
        PlaceKind::Terminal,
        "Energy core terminal",
    ),
    (
        r"Delving_Download_CoolingUnits",
        PlaceKind::Terminal,
        "Cooling units terminal",
    ),
    (
        r"Delving_Download_CoolingPipes",
        PlaceKind::Terminal,
        "Cooling pipes terminal",
    ),
    (
        r"Delving_Download_FuelReactor",
        PlaceKind::Terminal,
        "Fuel reactor terminal",
    ),
    (
        r"Delving_Download_SmallServer",
        PlaceKind::Terminal,
        "Server terminal",
    ),
    (
        r"Terminal_Delving_Diag",
        PlaceKind::Terminal,
        "Diagnostics terminal",
    ),
    (
        r"(Terminal|DisplayScreen)_Delving_Download",
        PlaceKind::Terminal,
        "Terminal",
    ),
    (r"Lever_01", PlaceKind::Lever, "Lever 1"),
    (r"Lever_02", PlaceKind::Lever, "Lever 2"),
    (r"Lever_03", PlaceKind::Lever, "Lever 3"),
    (r"Lever_04", PlaceKind::Lever, "Lever 4"),
    (r"Lever_05", PlaceKind::Lever, "Lever 5"),
    (r"Lever_06", PlaceKind::Lever, "Lever 6"),
    (r"Lever_07", PlaceKind::Lever, "Lever 7"),
    (r"Lever_08", PlaceKind::Lever, "Lever 8"),
    (r"Lever_09", PlaceKind::Lever, "Lever 9"),
    (
        r"Lever_.*PlasmaCanister",
        PlaceKind::Lever,
        "Fuel reactor lever",
    ),
    (r"Lever_", PlaceKind::Lever, "Lever"),
    (r"HardDrive", PlaceKind::Part, "Hard drive"),
    (
        r"SpawnBlade_TagPoint",
        PlaceKind::Blade,
        "Server blade can lie here",
    ),
    (
        r"SpawnPoint_BountyLaptop",
        PlaceKind::Laptop,
        "Laptop can stand here",
    ),
    (
        r"^surfacerelay_computer",
        PlaceKind::Board,
        "Compboard slots",
    ),
    (r"sparkplug_drone_slot", PlaceKind::Part, "Capacitor"),
    (
        r"sparkplug_generator_slot",
        PlaceKind::Part,
        "Capacitor slot",
    ),
    (r"powercell_slot", PlaceKind::Part, "Catalyst slot"),
    (r"laser_lens_slot", PlaceKind::Part, "Lens slot"),
    (r"powercell_storage", PlaceKind::Part, "Lasing catalysts"),
    (r"Powerbank_Slot", PlaceKind::Part, "Powerbank slot"),
    (r"Datapad_KeyCode", PlaceKind::Terminal, "Door code"),
    (r"^LoadingPlatform", PlaceKind::Lift, "Freight lift"),
    (
        r"^LandingArea|DropShipLanding",
        PlaceKind::Entrance,
        "Landing pad",
    ),
    (r"ShipSelectorKiosk", PlaceKind::Terminal, "Ship terminal"),
    (r"CommodityKiosk", PlaceKind::Terminal, "Commodity terminal"),
    (r"ShoppingKiosk", PlaceKind::Terminal, "Shop terminal"),
    (r"FineTerminal", PlaceKind::Terminal, "Fines terminal"),
    (r"HospitalCheckIn", PlaceKind::Terminal, "Hospital check-in"),
    (
        r"CloneLocationAdmin",
        PlaceKind::Terminal,
        "Respawn terminal",
    ),
    (r"(?i)^bed_hospital", PlaceKind::Bed, "Medical bed"),
    (r"Bed_Single_Medical", PlaceKind::Bed, "Medical bed"),
    (
        r"SalvageRepair-|SalvageableRepairable_([^D]|D[^e])",
        PlaceKind::Repair,
        "Repair spot",
    ),
    (r"^Ladder$", PlaceKind::Ladder, "Ladder"),
];
/// module a lift stands in: its kind and where it leads
pub const LIFT: &[(&str, PlaceKind, &str)] = &[
    (r"exfil", PlaceKind::Exit, "Way out"),
    (r"elev_atc|hangar_elev", PlaceKind::Lift, "Hangars"),
    (r"elev_habs", PlaceKind::Lift, "Habs"),
    (r"dung_exit", PlaceKind::Exit, "Way out"),
    (r"science_entrance", PlaceKind::Lift, "To Science"),
    (r"rewardroom", PlaceKind::Lift, "Reward deck"),
    (r"gateway_hangar", PlaceKind::Entrance, "Hangar"),
    (
        r"power_entrance|labs_to_power",
        PlaceKind::Lift,
        "To Engineering",
    ),
    (r"power_exit_lobby", PlaceKind::Lift, "From Engineering"),
    (r"power_exit", PlaceKind::Lift, "To the lobby"),
    (
        r"power_to_labs|labs_entrance",
        PlaceKind::Lift,
        "To Research",
    ),
    (r"labs_exit", PlaceKind::Lift, "From Research"),
    (r"science_exit", PlaceKind::Lift, "From Science"),
    (r"yormandi_entrance", PlaceKind::Lift, "To the Yormandi"),
    (r"yormandi_exit", PlaceKind::Lift, "From the Yormandi"),
];
