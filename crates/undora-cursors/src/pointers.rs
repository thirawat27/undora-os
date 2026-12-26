//! What each pointer looks like, on a square of 32 by 32.

use crate::shape::{Point, Shape};

/// A color from the top of the picture to its bottom.
pub type Paint = [u32; 2];

/// The other side of the color circle from the violet of the desktop, so that it is seen at once.
const FIRE: Paint = [0xFFA51F, 0xFF4A1C];
const ACCENT: Paint = [0x7A5CFF, 0x4B2FC4];
const GREEN: Paint = [0x1FBF75, 0x0E8F54];
const RED: Paint = [0xF0353D, 0xC4122A];
const WHITE: Paint = [0xFFFFFF; 2];

pub struct Layer {
    pub shape: Shape,
    pub paint: Paint,
    /// Whether it adds to the white outline and the shadow, or is drawn on what is there.
    pub solid: bool,
}

pub struct Pointer {
    pub name: &'static str,
    /// Other names that programs know it by. The numbers are from old programs of X11.
    pub others: &'static [&'static str],
    /// The point that clicks.
    pub hot: Point,
    /// How far the whole picture is turned, in degrees.
    pub turn: f32,
    /// One picture, or many that follow each other.
    pub frames: Vec<Vec<Layer>>,
}

fn solid(shape: Shape, paint: Paint) -> Layer {
    Layer { shape, paint, solid: true }
}

fn drawn(shape: Shape, paint: Paint) -> Layer {
    Layer { shape, paint, solid: false }
}

fn line(a: Point, b: Point, radius: f32) -> Shape {
    Shape::Line(a, b, radius)
}

/// An arrow with a feather of violet for a tail.
fn arrow() -> Vec<Layer> {
    vec![
        solid(line((15.0, 15.6), (19.6, 22.6), 1.9), ACCENT),
        solid(Shape::Corners(vec![(5.6, 4.6), (22.6, 12.4), (14.6, 14.9), (10.4, 22.0)], 1.5), FIRE),
    ]
}

/// The arrow with a round sign at its tail.
fn with_sign(paint: Paint, sign: Vec<Shape>) -> Vec<Layer> {
    let mut layers = arrow();
    layers.remove(0);
    layers.push(solid(Shape::Ring((22.4, 23.0), 0.0, 5.4), paint));
    layers.extend(sign.into_iter().map(|shape| drawn(shape, WHITE)));
    layers
}

/// The rings of `progress` and `wait`: a tail of violet that runs around.
fn spinning(middle: Point, radius: f32, half: f32, before: fn() -> Vec<Layer>) -> Vec<Vec<Layer>> {
    const FRAMES: usize = 24;
    let frame = |index: usize| {
        let angle = 360.0 * index as f32 / FRAMES as f32;
        let mut layers = before();
        layers.push(solid(Shape::Ring(middle, radius, half), FIRE));
        layers.push(drawn(Shape::Arc(middle, radius, half * 0.62, angle, 110.0), ACCENT));
        layers
    };
    (0..FRAMES).map(frame).collect()
}

/// Fingers and a palm, with a cuff of violet. Each finger has its left edge and how high it reaches.
fn hand(fingers: [(f32, f32); 4], thumb: Point) -> Vec<Layer> {
    let mut layers = vec![
        solid(Shape::Block((16.6, 26.6), (5.6, 2.0), 1.6), ACCENT),
        solid(line(thumb, (12.4, 21.6), 2.0), FIRE),
    ];
    layers.push(solid(Shape::Block((16.7, 20.2), (6.6, 5.2), 3.4), FIRE));
    layers.extend(fingers.map(|(x, top)| solid(line((x, top), (x, 19.0), 1.85), FIRE)));
    // The gaps between them.
    for pair in fingers.windows(2) {
        let (x, top) = ((pair[0].0 + pair[1].0) / 2.0, pair[0].1.max(pair[1].1));
        layers.push(drawn(line((x, top + 1.0), (x, 18.6), 0.3), [0xB53208; 2]));
    }
    layers
}

/// Two heads of an arrow, to the left and to the right, and what is between them.
fn both_ways(middle: Vec<Layer>) -> Vec<Layer> {
    let head = |x: f32, back: f32| Shape::Corners(vec![(x, 16.0), (back, 11.8), (back, 20.2)], 1.1);
    let mut layers = vec![solid(head(4.6, 9.8), FIRE), solid(head(27.4, 22.2), FIRE)];
    layers.extend(middle);
    layers
}

fn shaft() -> Vec<Layer> {
    vec![
        solid(line((9.0, 16.0), (23.0, 16.0), 1.5), FIRE),
        drawn(Shape::Ring((16.0, 16.0), 0.0, 1.5), ACCENT),
    ]
}

/// Between two columns or two rows.
fn bars() -> Vec<Layer> {
    let shaft = |a: f32, b: f32| solid(line((a, 16.0), (b, 16.0), 1.3), FIRE);
    let bar = |x: f32| solid(line((x, 8.6), (x, 23.4), 1.1), ACCENT);
    vec![shaft(8.0, 11.0), shaft(21.0, 24.0), bar(14.3), bar(17.7)]
}

fn glass(sign: Vec<Shape>) -> Vec<Layer> {
    let mut layers = vec![
        solid(line((19.0, 19.0), (25.6, 25.6), 2.1), ACCENT),
        solid(Shape::Ring((13.6, 13.6), 0.0, 9.0), FIRE),
        drawn(Shape::Ring((13.6, 13.6), 0.0, 6.4), [0xFFFFFF, 0xFFF1E3]),
    ];
    layers.extend(sign.into_iter().map(|shape| drawn(shape, FIRE)));
    layers
}

pub fn all() -> Vec<Pointer> {
    let mut all: Vec<Pointer> = Vec::new();
    let mut add = |name, others, hot, turn, frames| all.push(Pointer { name, others, hot, turn, frames });
    let tip = (4.6, 3.6);
    let middle = (16.0, 16.0);
    add("default", &["left_ptr", "arrow", "top_left_arrow", "X_cursor"], tip, 0.0, vec![arrow()]);
    let minus = |x: f32, y: f32, half: f32| line((x - half, y), (x + half, y), 0.85);
    let post = |x: f32, y: f32, half: f32| line((x, y - half), (x, y + half), 0.85);
    let badge = (22.4, 23.0);
    let help = vec![
        Shape::Arc((22.4, 21.4), 2.0, 0.8, -90.0, 230.0),
        line((22.4, 23.6), (22.4, 24.0), 0.75),
        Shape::Ring((22.4, 26.3), 0.0, 0.9),
    ];
    add(
        "help",
        &["question_arrow", "whats_this", "left_ptr_help", "dnd-ask"],
        tip,
        0.0,
        vec![with_sign(ACCENT, help)],
    );
    let plus = vec![minus(badge.0, badge.1, 2.7), post(badge.0, badge.1, 2.7)];
    add(
        "copy",
        &["dnd-copy", "1081e37283d90000800003c07f3ef6bf", "6407b0e94181790501fd1e167b474872"],
        tip,
        0.0,
        vec![with_sign(GREEN, plus)],
    );
    let link = vec![
        line((20.2, 25.2), (24.4, 21.0), 0.85),
        line((21.2, 20.8), (24.6, 20.8), 0.85),
        line((24.6, 20.8), (24.6, 24.2), 0.85),
    ];
    add(
        "alias",
        &["link", "dnd-link", "3085a0e285430894940527032f8b26df", "640fb0e74195791501fd1ed57b41487f"],
        tip,
        0.0,
        vec![with_sign(ACCENT, link)],
    );
    add(
        "no-drop",
        &["dnd-no-drop", "dnd-none", "03b6e0fcb3499374a867c041f52298f0"],
        tip,
        0.0,
        vec![with_sign(RED, vec![minus(badge.0, badge.1, 2.8)])],
    );
    let menu = [20.8, 23.0, 25.2].map(|y| minus(badge.0, y, 2.3)).to_vec();
    add("context-menu", &[], tip, 0.0, vec![with_sign(ACCENT, menu)]);
    add(
        "progress",
        &[
            "left_ptr_watch",
            "half-busy",
            "3ecb610c1bf2410f44200f48c40d3599",
            "08e8e1c95fe2fc01f976f1e063a24ccd",
        ],
        tip,
        0.0,
        spinning(badge, 3.9, 1.5, || {
            let mut layers = arrow();
            layers.remove(0);
            layers
        }),
    );
    add("wait", &["watch", "clock"], middle, 0.0, spinning(middle, 8.6, 2.7, Vec::new));

    let one = [(12.0, 5.8), (15.6, 13.4), (19.0, 14.2), (22.0, 15.4)];
    add(
        "pointer",
        &[
            "hand",
            "hand1",
            "hand2",
            "pointing_hand",
            "e29285e634086352946a0e7090d73106",
            "9d800788f1b08800ae810202380a0822",
        ],
        (12.0, 3.8),
        0.0,
        vec![hand(one, (8.2, 17.6))],
    );
    let open = [(11.4, 9.4), (14.9, 6.6), (18.4, 7.0), (21.9, 9.6)];
    add(
        "grab",
        &["openhand", "hand-open", "5aca4d189052212118709018842178c0"],
        middle,
        0.0,
        vec![hand(open, (7.0, 16.2))],
    );
    let closed = [(11.4, 13.8), (14.9, 13.0), (18.4, 13.2), (21.9, 14.2)];
    add(
        "grabbing",
        &["closedhand", "dnd-move", "208530c400c041818281048008011002"],
        middle,
        0.0,
        vec![hand(closed, (8.8, 19.0))],
    );

    let beam = || {
        vec![
            solid(line((16.0, 7.0), (16.0, 25.0), 1.15), FIRE),
            solid(line((12.8, 5.6), (16.0, 7.2), 1.0), FIRE),
            solid(line((19.2, 5.6), (16.0, 7.2), 1.0), FIRE),
            solid(line((12.8, 26.4), (16.0, 24.8), 1.0), FIRE),
            solid(line((19.2, 26.4), (16.0, 24.8), 1.0), FIRE),
            drawn(line((14.6, 18.4), (17.4, 18.4), 0.9), ACCENT),
        ]
    };
    add("text", &["xterm", "ibeam"], middle, 0.0, vec![beam()]);
    add("vertical-text", &[], middle, 90.0, vec![beam()]);
    let cross = || {
        let arm = |a: Point, b: Point| solid(line(a, b, 1.0), FIRE);
        vec![
            arm((16.0, 5.0), (16.0, 12.4)),
            arm((16.0, 19.6), (16.0, 27.0)),
            arm((5.0, 16.0), (12.4, 16.0)),
            arm((19.6, 16.0), (27.0, 16.0)),
            solid(Shape::Ring(middle, 0.0, 1.2), ACCENT),
        ]
    };
    add(
        "crosshair",
        &["cross", "cross_reverse", "diamond_cross", "tcross", "color-picker", "pencil"],
        middle,
        0.0,
        vec![cross()],
    );
    add(
        "cell",
        &["plus"],
        middle,
        0.0,
        vec![vec![
            solid(line((16.0, 8.0), (16.0, 24.0), 2.2), FIRE),
            solid(line((8.0, 16.0), (24.0, 16.0), 2.2), FIRE),
            drawn(Shape::Ring(middle, 0.0, 1.5), ACCENT),
        ]],
    );
    let stop =
        vec![solid(Shape::Ring(middle, 8.4, 2.0), RED), solid(line((10.2, 10.2), (21.8, 21.8), 1.9), RED)];
    add("not-allowed", &["forbidden", "circle", "crossed_circle", "pirate"], middle, 0.0, vec![stop]);

    // The pointer for an edge is the same as for the way in which it moves.
    add(
        "ew-resize",
        &[
            "e-resize",
            "w-resize",
            "sb_h_double_arrow",
            "h_double_arrow",
            "size_hor",
            "left_side",
            "right_side",
            "028006030e0e7ebffc7f7070c0600140",
        ],
        middle,
        0.0,
        vec![both_ways(shaft())],
    );
    add(
        "ns-resize",
        &[
            "n-resize",
            "s-resize",
            "sb_v_double_arrow",
            "v_double_arrow",
            "size_ver",
            "top_side",
            "bottom_side",
            "00008160000006810000408080010102",
        ],
        middle,
        90.0,
        vec![both_ways(shaft())],
    );
    add(
        "nesw-resize",
        &[
            "ne-resize",
            "sw-resize",
            "size_bdiag",
            "fd_double_arrow",
            "top_right_corner",
            "bottom_left_corner",
            "fcf1c3c7cd4491d801f1e1c78f100000",
        ],
        middle,
        45.0,
        vec![both_ways(shaft())],
    );
    add(
        "nwse-resize",
        &[
            "nw-resize",
            "se-resize",
            "size_fdiag",
            "bd_double_arrow",
            "top_left_corner",
            "bottom_right_corner",
            "c7088f0f3e6c8088236ef8e1e3e70000",
        ],
        middle,
        135.0,
        vec![both_ways(shaft())],
    );
    add("col-resize", &["split_h", "14fef782d02440884392942c11205230"], middle, 0.0, vec![both_ways(bars())]);
    add(
        "row-resize",
        &["split_v", "2870a09082c103050810ffdffffe0204"],
        middle,
        90.0,
        vec![both_ways(bars())],
    );
    let four = || {
        // No ground shows between the heads.
        let mut layers = vec![solid(Shape::Block(middle, (5.4, 5.4), 1.0), WHITE)];
        layers.extend(both_ways(shaft()));
        let head = |y: f32, back: f32| Shape::Corners(vec![(16.0, y), (11.8, back), (20.2, back)], 1.1);
        layers.extend([
            solid(head(4.6, 9.8), FIRE),
            solid(head(27.4, 22.2), FIRE),
            solid(line((16.0, 9.0), (16.0, 23.0), 1.5), FIRE),
            drawn(Shape::Ring(middle, 0.0, 1.9), ACCENT),
        ]);
        layers
    };
    add(
        "all-scroll",
        &[
            "move",
            "fleur",
            "size_all",
            "all-resize",
            "4498f0e0c1937ffe01fd06f973665830",
            "9081237383d90e509aa00f00170e968f",
        ],
        middle,
        0.0,
        vec![four()],
    );
    add(
        "zoom-in",
        &["f41c0e382c94c0958e07017e42b00462"],
        (13.6, 13.6),
        0.0,
        vec![glass(vec![minus(13.6, 13.6, 3.2), post(13.6, 13.6, 3.2)])],
    );
    add(
        "zoom-out",
        &["f41c0e382c97c0938e07017e42800402"],
        (13.6, 13.6),
        0.0,
        vec![glass(vec![minus(13.6, 13.6, 3.2)])],
    );
    all
}
