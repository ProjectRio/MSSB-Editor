//! What stands in each park, and what its code takes: `park_parts` does the work.

/// What ends the list of a kind.
pub(super) enum Ends {
    /// A row of this type.
    Type(f64),
    /// As many rows as the table has: one can't be added or removed.
    Never,
}

/// What else has to change with a row.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum With {
    Nothing,
    /// The game goes through the boxes a ball is tested against in the order of `group`, and
    /// takes the plants in the order of their rows.
    GroupIsRow,
    /// `zone` picks the four corners a Klaptrap walks between, and its box is the zone with
    /// the number of its row.
    Zone,
    /// The post a Chain Chomp is tied to is a value of its own.
    Post,
}

/// Which of the prop pack's models a thing is drawn with.
pub(super) enum Model {
    /// The same for all.
    All(&'static [u32]),
    /// By row.
    Row(&'static [&'static [u32]]),
    /// By the value of the first field.
    Field(&'static [(f64, &'static [u32])]),
}

pub(super) struct FieldDef {
    pub id: &'static str,
    pub label: &'static str,
    pub table: usize,
    pub col: &'static str,
    /// Values to choose from, with what they are called.
    pub options: &'static [(f64, &'static str)],
    pub layout: Option<&'static str>,
}

pub(super) struct KindDef {
    pub id: &'static str,
    pub name: &'static str,
    pub plural: &'static str,
    /// What each row is called, when they aren't alike.
    pub names: &'static [&'static str],
    pub help: &'static str,
    pub layout: Option<&'static str>,
    /// The table of places, and those with other values of the same rows.
    pub tables: &'static [&'static str],
    pub pos: [&'static str; 3],
    /// Whether the code turns the table's y around before it uses it, so that up is more.
    pub y_up: bool,
    /// The table and column of the turn, and whether the code turns it around.
    pub turn: Option<(usize, &'static str, bool)>,
    pub scale: Option<[&'static str; 3]>,
    /// How large the game draws the model.
    pub size: f64,
    /// Whether its height is used.
    pub height: bool,
    pub ends: Ends,
    pub min: usize,
    pub max: usize,
    /// Why there can't be more, or fewer.
    pub most: &'static str,
    pub least: &'static str,
    pub with: With,
    pub model: Model,
    pub fields: &'static [FieldDef],
}

const POS: [&str; 3] = ["pos.x", "pos.y", "pos.z"];
const SCALE: [&str; 3] = ["scale.x", "scale.y", "scale.z"];

/// What most kinds share.
const PLAIN: KindDef = KindDef {
    id: "",
    name: "",
    plural: "",
    names: &[],
    help: "",
    layout: None,
    tables: &[],
    pos: POS,
    y_up: false,
    turn: None,
    scale: None,
    size: 1.0,
    height: true,
    ends: Ends::Never,
    min: 0,
    max: 0,
    most: "",
    least: "",
    with: With::Nothing,
    model: Model::All(&[]),
    fields: &[],
};

const PANELS: &[(f64, &str)] = &[
    (0.0, "Coin panel 2"),
    (1.0, "Coin panel 1"),
    (2.0, "Slot machine"),
    (3.0, "Out"),
    (4.0, "Single"),
    (5.0, "Double"),
    (6.0, "Triple"),
    (7.0, "Home run"),
];
const WALL_PANELS: &[(f64, &str)] = &[
    (8.0, "Coin panel 2"),
    (9.0, "Coin panel 1"),
    (10.0, "Slot machine"),
    (11.0, "Out"),
    (12.0, "Single"),
    (13.0, "Double"),
    (14.0, "Triple"),
    (15.0, "Home run"),
];

const fn wall_panel(table: usize, layout: &'static str) -> FieldDef {
    FieldDef {
        id: layout,
        label: "Panel",
        table,
        col: "type",
        options: WALL_PANELS,
        layout: Some(layout),
    }
}

const GROUND_PANEL: KindDef = KindDef {
    name: "Ground panel",
    plural: "Ground panels",
    help: "Each number of players has its own set.",
    turn: Some((0, "rotY", false)),
    height: false,
    ends: Ends::Type(27.0),
    min: 7,
    max: 14,
    most: "The game has room for 14 ground panels.",
    least: "The game needs 7 ground panels for a ball to hit the 7 wall panels.",
    // each is drawn with the frame, model 55
    model: Model::Field(&[
        (0.0, &[2, 55]),
        (1.0, &[4, 55]),
        (2.0, &[6, 55]),
        (3.0, &[8, 55]),
        (4.0, &[10, 55]),
        (5.0, &[12, 55]),
        (6.0, &[14, 55]),
        (7.0, &[16, 55]),
    ]),
    fields: &[FieldDef {
        id: "type",
        label: "Panel",
        table: 0,
        col: "type",
        options: PANELS,
        layout: None,
    }],
    ..PLAIN
};

/// The sets of Toy Field, by how it is played.
pub(super) const TOY_LAYOUTS: [(&str, &str); 4] = [
    ("2", "2 players"),
    ("3", "3 players"),
    ("4", "4 players"),
    ("hits", "All hits"),
];

/// The kinds of each park, in the order of `stadiums::NAMES`.
pub(super) static KINDS: [&[KindDef]; 7] = [
    &[KindDef {
        id: "trees",
        name: "Palm tree",
        plural: "Palm trees",
        help: "Scenery: a ball goes through it.",
        tables: &["marioStadiumTrees"],
        turn: Some((0, "rotation", false)),
        scale: Some(SCALE),
        ends: Ends::Type(4.0),
        max: 10,
        most: "The game has room for 10 palm trees.",
        model: Model::All(&[7, 13]),
        ..PLAIN
    }],
    &[
        KindDef {
            id: "thwomps",
            name: "Thwomp",
            plural: "Thwomps",
            help: "Shown where it waits. It falls straight down.",
            tables: &["thwompPlacements"],
            turn: Some((0, "rotation", false)),
            ends: Ends::Type(7.0),
            max: 10,
            most: "The game has room for 10 Thwomps.",
            model: Model::All(&[6]),
            ..PLAIN
        },
        KindDef {
            id: "fireballs",
            name: "Fireball",
            plural: "Fireballs",
            help: "Shown where it comes out.",
            tables: &["castleFireballSpawners"],
            ends: Ends::Type(7.0),
            max: 10,
            most: "The game has room for 10 fireballs.",
            model: Model::All(&[8]),
            ..PLAIN
        },
        KindDef {
            id: "star-panels",
            name: "Star panel",
            plural: "Star panels",
            help: "Gives a star when a ball hits it. One on the ground always lies flat on it.",
            tables: &["castleStarPadPlacements"],
            turn: Some((0, "rotation", false)),
            ends: Ends::Type(7.0),
            max: 10,
            most: "The game has room for 10 star panels.",
            model: Model::Field(&[(4.0, &[10]), (5.0, &[12])]),
            fields: &[FieldDef {
                id: "type",
                label: "Where",
                table: 0,
                col: "type",
                options: &[(4.0, "On a wall"), (5.0, "On the ground")],
                layout: None,
            }],
            ..PLAIN
        },
    ],
    &[
        KindDef {
            id: "chomps",
            name: "Chain Chomp",
            plural: "Chain Chomps",
            help: "The end of its chain moves with it. Each stays on its own side of the field.",
            tables: &["chompPlacementConfig"],
            pos: ["position.x", "position.y", "position.z"],
            turn: Some((0, "awakeRotation.y", true)),
            size: 0.75,
            height: false,
            min: 2,
            max: 2,
            most: "The game has one Chain Chomp for each side of the field.",
            least: "The game draws both chains even without a Chain Chomp.",
            with: With::Post,
            model: Model::Row(&[&[2], &[4]]),
            ..PLAIN
        },
        KindDef {
            id: "sandstorms",
            name: "Sandstorm",
            plural: "Sandstorms",
            help: "Shown where it waits.",
            tables: &["TornadoPlacementConfig"],
            pos: ["restPos.x", "restPos.y", "restPos.z"],
            y_up: true,
            turn: Some((0, "restYaw", false)),
            ends: Ends::Type(13.0),
            max: 5,
            most: "The game has room for 5 sandstorms.",
            model: Model::All(&[11]),
            ..PLAIN
        },
        KindDef {
            id: "stars",
            name: "Sand star",
            plural: "Sand stars",
            help: "Gives a star when a ball lands on it.",
            tables: &["sandStarPlacementConfig"],
            y_up: true,
            height: false,
            ends: Ends::Type(13.0),
            max: 3,
            most: "The park has models for 3 sand stars.",
            model: Model::Row(&[&[20], &[22], &[24]]),
            ..PLAIN
        },
        KindDef {
            id: "trees",
            name: "Tree",
            plural: "Trees",
            help: "Scenery: a ball goes through it.",
            tables: &["palaceTreePlacements"],
            turn: Some((0, "rotY", true)),
            scale: Some(SCALE),
            ends: Ends::Type(13.0),
            max: 10,
            most: "The game has room for 10 trees.",
            model: Model::All(&[17]),
            ..PLAIN
        },
    ],
    &[KindDef {
        id: "plants",
        name: "Piranha Plant",
        plural: "Piranha Plants",
        help: "Shown full grown. In the game it is small until it comes out.",
        tables: &["plantPlacements"],
        turn: Some((0, "rotation", false)),
        height: false,
        ends: Ends::Type(2.0),
        max: 10,
        most: "The game has room for 10 Piranha Plants.",
        with: With::GroupIsRow,
        model: Model::All(&[2]),
        ..PLAIN
    }],
    &[KindDef {
        id: "blocks",
        name: "Block",
        plural: "Blocks",
        help: "Its shadow moves with it.",
        tables: &["gardenBlockPlacements"],
        pos: ["x", "y", "z"],
        turn: Some((0, "rotation", false)),
        // the pieces of a broken one come next
        ends: Ends::Type(5.0),
        max: 20,
        most: "The game has room for 20 blocks.",
        model: Model::Field(&[(0.0, &[2]), (1.0, &[7]), (2.0, &[9]), (3.0, &[11])]),
        fields: &[FieldDef {
            id: "type",
            label: "Block",
            table: 0,
            col: "type",
            options: &[
                (0.0, "Brick"),
                (1.0, "Used"),
                (2.0, "Note"),
                (3.0, "Question mark"),
            ],
            layout: None,
        }],
        ..PLAIN
    }],
    &[
        KindDef {
            id: "cannons",
            name: "Barrel cannon",
            plural: "Barrel cannons",
            help: "Its barrel moves with it. It turns to aim during a play.",
            tables: &["barrelLauncherPlacements"],
            y_up: true,
            turn: Some((0, "rotY", true)),
            ends: Ends::Type(6.0),
            min: 2,
            max: 2,
            most: "The game picks the cannon that fires from two.",
            least: "The game picks the cannon that fires from two.",
            model: Model::All(&[8]),
            ..PLAIN
        },
        KindDef {
            id: "klaptraps",
            name: "Klaptrap",
            plural: "Klaptraps",
            help: "The area it walks in moves with it.",
            tables: &["klaptrapPlacements"],
            y_up: true,
            turn: Some((0, "rotY", true)),
            height: false,
            ends: Ends::Type(6.0),
            max: 3,
            most: "The game has areas to walk in for 3 Klaptraps.",
            with: With::Zone,
            model: Model::All(&[10]),
            ..PLAIN
        },
    ],
    &[
        KindDef {
            id: "ground-panels-2",
            layout: Some("2"),
            tables: &["toyFieldLayout2P"],
            ..GROUND_PANEL
        },
        KindDef {
            id: "ground-panels-3",
            layout: Some("3"),
            tables: &["toyFieldLayout3P"],
            ..GROUND_PANEL
        },
        KindDef {
            id: "ground-panels-4",
            layout: Some("4"),
            tables: &["toyFieldLayout4P"],
            ..GROUND_PANEL
        },
        KindDef {
            id: "ground-panels-hits",
            layout: Some("hits"),
            tables: &["toyFieldLayoutAllHits"],
            ..GROUND_PANEL
        },
        KindDef {
            id: "wall-panels",
            name: "Wall panel",
            plural: "Wall panels",
            help: "They stand in the same places for any number of players.",
            tables: &[
                "wallPanelPositions",
                "wallPanelAngles",
                "toyFieldWallTypes2P",
                "toyFieldWallTypes3P",
                "toyFieldWallTypes4P",
                "toyFieldWallTypesAllHits",
            ],
            pos: ["0", "1", "2"],
            turn: Some((1, "Value", false)),
            height: false,
            min: 7,
            max: 7,
            most: "The park has places for 7 wall panels.",
            least: "Each wall panel has a letter of its own behind it.",
            // each is drawn with the frame, model 57
            model: Model::Field(&[
                (8.0, &[18, 57]),
                (9.0, &[20, 57]),
                (10.0, &[22, 57]),
                (11.0, &[24, 57]),
                (12.0, &[26, 57]),
                (13.0, &[28, 57]),
                (14.0, &[30, 57]),
                (15.0, &[32, 57]),
            ]),
            fields: &[
                wall_panel(2, "2"),
                wall_panel(3, "3"),
                wall_panel(4, "4"),
                wall_panel(5, "hits"),
            ],
            ..PLAIN
        },
        KindDef {
            id: "letters",
            name: "Letter",
            plural: "Letters",
            names: &["H", "O", "M", "E", "R", "U", "N"],
            help: "Pops up when the wall panel in front of it is hit.",
            tables: &["propPositions", "propAngles"],
            pos: ["0", "1", "2"],
            turn: Some((1, "Value", false)),
            min: 7,
            max: 7,
            most: "The sign has 7 letters.",
            least: "The sign has 7 letters.",
            model: Model::Row(&[&[34], &[37], &[40], &[43], &[46], &[49], &[52]]),
            ..PLAIN
        },
    ],
];
