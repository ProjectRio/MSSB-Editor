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

/// A number of each one, with the values it can have.
pub(super) struct NumDef {
    pub id: &'static str,
    pub label: &'static str,
    pub col: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// How the code reads the two numbers that say where something is thrown.
#[derive(Clone, Copy)]
pub(super) enum Way {
    /// Whole degrees from the right of the field, against the clock.
    Fireball,
    /// Degrees from straight out, with the clock. The second can be less than 0.
    Sandstorm,
    /// Degrees from home plate, against the clock.
    Plant,
}

/// Where one throws a ball or flies to. The game picks a direction between two.
pub(super) struct AimDef {
    pub id: &'static str,
    pub label: &'static str,
    pub start: &'static str,
    pub spread: &'static str,
    pub way: Way,
    /// The least the spread can be. The code divides by it for some.
    pub least: f64,
    /// How long to draw it. Not how far a ball goes.
    pub reach: f64,
}

/// Which of a table's values a rule is.
#[derive(Clone, Copy)]
pub(super) enum At {
    One(usize),
    /// This column of the park's row, in a table with this many. The European version has the
    /// table twice, for 50 and 60 Hz.
    Park(usize, usize),
    /// The same, but only the park's first row, which is the one for matches.
    Match(usize, usize),
}

/// What a number in the table is, and how the page has it.
#[derive(Clone, Copy)]
pub(super) enum How {
    Plain,
    /// One of these.
    Choice(&'static [(f64, &'static str)]),
    /// Red, green and blue after each other. The page has them as one number.
    Colour,
    /// The page has this many times the number. Whether the table's is a whole number.
    Times(f64, bool),
    /// A light's direction, seen from above in degrees with the clock from straight out. The
    /// table has where it shines to, and 4096 for the whole circle.
    From,
    /// A light's height above the horizon in degrees. The table counts from straight below.
    Height,
}

/// A number that holds for all of a kind, or for the park.
pub(super) struct RuleDef {
    pub id: &'static str,
    pub label: &'static str,
    pub table: &'static str,
    pub at: At,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub how: How,
}

pub(super) struct RulesDef {
    pub id: &'static str,
    pub name: &'static str,
    /// The kind it is about. None for the park.
    pub kind: Option<&'static str>,
    /// Where the park's own are in the list.
    pub item: &'static str,
    pub help: &'static str,
    /// What of it is in the code, where a number can't reach it.
    pub code: &'static str,
    pub rules: &'static [RuleDef],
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
    pub numbers: &'static [NumDef],
    pub aims: &'static [AimDef],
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
    numbers: &[],
    aims: &[],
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
    help:
        "Each number of players has its own set. The floor has a hole under each, which shows once \
           the panel is moved.",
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
            aims: &[AimDef {
                id: "aim",
                label: "Flies",
                start: "launchAngleBase",
                spread: "launchAngleSpread",
                way: Way::Fireball,
                least: 1.0,
                reach: 12.0,
            }],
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
            numbers: &[NumDef {
                id: "spin",
                label: "Spin",
                col: "spinSpeed",
                unit: "°/frame",
                min: 0.1,
                max: 45.0,
                step: 0.5,
            }],
            aims: &[
                AimDef {
                    id: "right",
                    label: "Throws, turning right",
                    start: "releaseBaseForward",
                    spread: "releaseSpanForward",
                    way: Way::Sandstorm,
                    least: 0.0,
                    reach: 25.0,
                },
                AimDef {
                    id: "left",
                    label: "Throws, turning left",
                    start: "releaseBaseBackward",
                    spread: "releaseSpanBackward",
                    way: Way::Sandstorm,
                    least: 0.0,
                    reach: 25.0,
                },
            ],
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
        help: "Small until it comes out. Choose Full-grown plants to see its full size.",
        tables: &["plantPlacements"],
        turn: Some((0, "rotation", false)),
        height: false,
        ends: Ends::Type(2.0),
        max: 10,
        most: "The game has room for 10 Piranha Plants.",
        with: With::GroupIsRow,
        model: Model::All(&[2]),
        aims: &[AimDef {
            id: "aim",
            label: "Spits",
            start: "spitAngleBase",
            spread: "spitAngleRange",
            way: Way::Plant,
            least: 1.0,
            reach: 15.0,
        }],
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
            model: Model::Row(&[
                &[34, 59],
                &[37, 59],
                &[40, 59],
                &[43, 59],
                &[46, 59],
                &[49, 59],
                &[52, 59],
            ]),
            ..PLAIN
        },
    ],
];

const fn rule(id: &'static str, label: &'static str, table: &'static str, n: usize) -> RuleDef {
    RuleDef {
        id,
        label,
        table,
        at: At::One(n),
        unit: "×",
        min: 0.0,
        max: 2.0,
        step: 0.05,
        how: How::Plain,
    }
}

const fn speed(id: &'static str, label: &'static str, table: &'static str, n: usize) -> RuleDef {
    RuleDef {
        unit: "m/frame",
        min: 0.01,
        max: 20.0,
        step: 0.5,
        ..rule(id, label, table, n)
    }
}

const fn bounce(id: &'static str, label: &'static str, col: usize) -> RuleDef {
    RuleDef {
        at: At::Park(col, 5),
        ..rule(id, label, "ballBounceConstants", 0)
    }
}

const fn pad(id: &'static str, label: &'static str, col: usize) -> RuleDef {
    rule(id, label, "toyFieldPadBounceConstants", col)
}

/// What the park's own rules are called in the list.
const BALL: &str = "How the ball plays";
const SKY: &str = "Fog, sky and sun";
const LIGHT: &str = "Light";

const BOUNCE: RulesDef = RulesDef {
    id: "bounce",
    name: "Ball bounce",
    kind: None,
    item: BALL,
    help: "How much of its speed the ball keeps. 1 keeps all of it, 0 stops the ball.",
    code: "",
    rules: &[
        bounce("up-first", "Up, first bounce", 0),
        bounce("up-later", "Up, later bounces", 1),
        bounce("out-first", "Forward, first bounce", 2),
        bounce("out-later", "Forward, later bounces", 3),
        bounce("roll", "Rolling, each frame", 4),
        RuleDef {
            at: At::Park(0, 1),
            ..rule("wall", "Off a wall", "stadiumWallHitSpeedKept", 0)
        },
    ],
};

const fn look(id: &'static str, label: &'static str, table: &'static str, at: At) -> RuleDef {
    RuleDef {
        at,
        unit: "m",
        min: -1000.0,
        max: 1000.0,
        step: 5.0,
        ..rule(id, label, table, 0)
    }
}

const fn colour(id: &'static str, label: &'static str, table: &'static str, at: At) -> RuleDef {
    RuleDef {
        unit: "",
        min: 0.0,
        max: 0xFF_FFFF as f64,
        step: 1.0,
        how: How::Colour,
        ..look(id, label, table, at)
    }
}

const fn draw(col: usize) -> At {
    At::Park(col, 45)
}

const FOG: RulesDef = RulesDef {
    id: "fog",
    name: "Fog",
    kind: None,
    item: SKY,
    help: "What is far from the camera takes on this colour. You see it in the game, not here.",
    code: "",
    rules: &[
        RuleDef {
            unit: "",
            min: 0.0,
            max: 7.0,
            step: 1.0,
            how: How::Choice(&[
                (0.0, "None"),
                (2.0, "Even"),
                (4.0, "Thick early"),
                (5.0, "Thick early, soft start"),
                (6.0, "Thick late"),
                (7.0, "Thick late, soft end"),
            ]),
            ..look("kind", "Fog", "stadiumDrawSettings", draw(3))
        },
        colour("colour", "Colour", "stadiumDrawSettings", draw(0)),
        RuleDef {
            min: 0.0,
            ..look("start", "Starts at", "stadiumDrawSettings", draw(4))
        },
        RuleDef {
            min: 1.0,
            ..look("end", "Full at", "stadiumDrawSettings", draw(5))
        },
    ],
};

const SUN: RulesDef = RulesDef {
    id: "sky",
    name: "Sky, sun and shadows",
    kind: None,
    item: SKY,
    help: "The sun is where the glare is when the camera looks at it. Shadows fall away from the \
           main light, which is under Light.",
    code: "",
    rules: &[
        RuleDef {
            unit: "°/min",
            min: -360.0,
            max: 360.0,
            step: 1.0,
            // radians in each of 60 frames a second
            how: How::Times(3600.0 * 180.0 / std::f64::consts::PI, false),
            ..look("turn", "Sky turns", "stadiumDrawSettings", draw(36))
        },
        RuleDef {
            unit: "%",
            min: 0.0,
            max: 100.0,
            how: How::Times(100.0 / 255.0, true),
            ..look("shadow", "Shadow darkness", "stadiumDrawSettings", draw(42))
        },
        look("sun-x", "Sun, right of home", "sunLayers", At::Park(48, 60)),
        look("sun-z", "Sun, out from home", "sunLayers", At::Park(50, 60)),
        RuleDef {
            how: How::Times(-1.0, false),
            ..look("sun-y", "Sun, height", "sunLayers", At::Park(49, 60))
        },
    ],
};

const fn lamp(
    id: &'static str,
    name: &'static str,
    help: &'static str,
    rules: &'static [RuleDef],
) -> RulesDef {
    RulesDef {
        id,
        name,
        kind: None,
        item: LIGHT,
        help,
        code: "",
        rules,
    }
}

/// The three rules of light `$n`.
macro_rules! light {
    ($n:literal) => {
        &[
            colour("colour", "Colour", LIGHTS, At::Match($n * 6 + 3, 28)),
            RuleDef {
                unit: "°",
                min: -360.0,
                max: 360.0,
                how: How::From,
                ..look("from", "Comes from", LIGHTS, At::Match($n * 6 + 2, 28))
            },
            RuleDef {
                unit: "°",
                min: -90.0,
                max: 90.0,
                how: How::Height,
                ..look("height", "Height", LIGHTS, At::Match($n * 6 + 1, 28))
            },
        ]
    };
}

const LIGHTS: &str = "inputParams";
const LIGHT_1: RulesDef = lamp(
    "light-1",
    "Main light",
    "The lights fall on the players and on the things in the park. The park has its own light and \
     shade in its model. A direction of 0° is straight out from home, and 90° is right. These are \
     for matches: the minigames have lights of their own, which are in Game values.",
    light!(0),
);
const LIGHT_2: RulesDef = lamp("light-2", "Second light", "", light!(1));
const LIGHT_3: RulesDef = lamp("light-3", "Third light", "", light!(2));
const LIGHT_4: RulesDef = lamp(
    "light-4",
    "Fourth light",
    "In most parks it comes from below, for what the grass throws back.",
    light!(3),
);
const LIGHT_ALL: RulesDef = lamp(
    "light-all",
    "From all sides",
    "",
    &[colour("colour", "Colour", LIGHTS, At::Match(24, 28))],
);

const FEET: RulesDef = RulesDef {
    id: "footprints",
    name: "Footprints",
    kind: None,
    item: "Footprints",
    help: "Whether players leave footprints. In the original game they do in Wario Palace.",
    code: "",
    rules: &[
        RuleDef {
            unit: "",
            min: 0.0,
            max: 1.0,
            step: 1.0,
            how: How::Choice(&[(0.0, "No"), (1.0, "Yes")]),
            ..look(
                "on",
                "Footprints",
                "stadiumFootprintsEnabled",
                At::Match(0, 1),
            )
        },
        colour(
            "colour",
            "Colour",
            "stadiumFootprintColors",
            At::Match(0, 3),
        ),
    ],
};

/// What every park has besides the ball.
pub(super) static LOOK: [RulesDef; 8] = [
    FOG, SUN, LIGHT_1, LIGHT_2, LIGHT_3, LIGHT_4, LIGHT_ALL, FEET,
];

/// What holds for a whole kind or park, in the order of `KINDS`.
pub(super) static RULES: [&[RulesDef]; 7] = [
    &[BOUNCE],
    &[
        BOUNCE,
        RulesDef {
            id: "thwomp-falls",
            name: "All Thwomps",
            kind: Some("thwomps"),
            item: "",
            help: "For each pitch, every Thwomp gets one of these three speeds.",
            code: "How close a ball has to come, and how long a Thwomp stays down.",
            rules: &[
                speed("1", "Falls at", "thwompFallSpeeds", 0),
                speed("2", "or at", "thwompFallSpeeds", 1),
                speed("3", "or at", "thwompFallSpeeds", 2),
            ],
        },
        RulesDef {
            id: "fireball-flies",
            name: "All fireballs",
            kind: Some("fireballs"),
            item: "",
            help: "Each fireball gets one of these three speeds along the ground.",
            code: "How high they fly, and how long they wait.",
            rules: &[
                RuleDef {
                    step: 0.01,
                    max: 2.0,
                    ..speed("1", "Flies at", "castleFireballSpeeds", 0)
                },
                RuleDef {
                    step: 0.01,
                    max: 2.0,
                    ..speed("2", "or at", "castleFireballSpeeds", 1)
                },
                RuleDef {
                    step: 0.01,
                    max: 2.0,
                    ..speed("3", "or at", "castleFireballSpeeds", 2)
                },
            ],
        },
    ],
    &[BOUNCE],
    &[
        BOUNCE,
        RulesDef {
            id: "plant-moves",
            name: "All Piranha Plants",
            kind: Some("plants"),
            item: "",
            help: "The game picks one of three each time, for how long a plant takes to come out \
                   and for how fast it snaps at the ball.",
            code: "How close a ball has to come, and how often a plant gives a star.",
            rules: &[
                RuleDef {
                    unit: "frames",
                    min: 1.0,
                    max: 255.0,
                    step: 1.0,
                    ..rule("out-1", "Comes out in", "popUpDurations", 0)
                },
                RuleDef {
                    unit: "frames",
                    min: 1.0,
                    max: 255.0,
                    step: 1.0,
                    ..rule("out-2", "or in", "popUpDurations", 1)
                },
                RuleDef {
                    unit: "frames",
                    min: 1.0,
                    max: 255.0,
                    step: 1.0,
                    ..rule("out-3", "or in", "popUpDurations", 2)
                },
                RuleDef {
                    min: 0.1,
                    max: 5.0,
                    step: 0.1,
                    ..rule("snap-1", "Snaps at", "animSpeeds", 0)
                },
                RuleDef {
                    min: 0.1,
                    max: 5.0,
                    step: 0.1,
                    ..rule("snap-2", "or at", "animSpeeds", 1)
                },
                RuleDef {
                    min: 0.1,
                    max: 5.0,
                    step: 0.1,
                    ..rule("snap-3", "or at", "animSpeeds", 2)
                },
            ],
        },
    ],
    &[BOUNCE],
    &[
        BOUNCE,
        RulesDef {
            id: "klaptrap-slows",
            name: "All Klaptraps",
            kind: Some("klaptraps"),
            item: "",
            help: "How much of the speed a fielder keeps for each Klaptrap that hangs on.",
            code: "How fast a Klaptrap walks and runs.",
            rules: &[rule(
                "slow",
                "Fielder's speed",
                "klaptrapSpeedMultiplier",
                0,
            )],
        },
    ],
    &[
        BOUNCE,
        RulesDef {
            id: "pad-bounce",
            name: "Bounce on a ground panel",
            kind: None,
            item: BALL,
            help: "The same as Ball bounce, for a ball that lands on a ground panel.",
            code: "",
            rules: &[
                pad("up-first", "Up, first bounce", 0),
                pad("up-later", "Up, later bounces", 1),
                pad("out-first", "Forward, first bounce", 2),
                pad("out-later", "Forward, later bounces", 3),
                pad("roll", "Rolling, each frame", 4),
            ],
        },
    ],
];
