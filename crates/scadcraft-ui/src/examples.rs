//! Built-in example models shown in the example picker.

pub struct Example {
    pub name: &'static str,
    pub file: &'static str,
    pub source: &'static str,
}

pub const EXAMPLES: &[Example] = &[
    Example {
        name: "Parametric enclosure",
        file: "enclosure.scad",
        source: r#"/* [Enclosure] */
// Outer width
width = 72; // [30:140]
// Outer depth
depth = 48; // [24:110]
// Overall height
height = 30; // [12:80]
// Wall thickness
wall = 2.4; // [1:0.2:6]
// Corner radius
radius = 7; // [0:0.5:20]
// Base screw holes diameter
screw_d = 4.2; // [1.5:0.1:10]

$fn = 48;

module rounded_slab(size, r, z) {
    hull()
        for (x = [r, size.x - r], y = [r, size.y - r])
            translate([x, y, z])
                cylinder(h = size.z, r = r);
}

module enclosure() {
    difference() {
        rounded_slab([width, depth, height], radius, 0);

        // Hollow interior, open at the top
        translate([wall, wall, wall])
            rounded_slab(
                [width - 2 * wall, depth - 2 * wall, height],
                max(radius - wall, 0.25),
                wall
            );

        // Four through-holes in the base corners
        for (x = [wall + 3.2, width - wall - 3.2])
            for (y = [wall + 3.2, depth - wall - 3.2])
                translate([x, y, -1])
                    cylinder(h = wall + 2, d = screw_d);
    }
}

// Optional mounting ears
module ears() {
    for (side = [0, 1])
        mirror([0, side, 0])
            translate([width / 2, depth + 3, wall])
                difference() {
                    hull() {
                        translate([0, 0, -wall])
                            cube([18, 12, wall], center = true);
                        translate([0, 0, -wall])
                            cylinder(h = wall, d = 12, center = true);
                    }
                    cylinder(h = 10, d = screw_d, center = true);
                }
}

union() {
    enclosure();
    ears();
}
"#,
    },
    Example {
        name: "Twisted vase",
        file: "vase.scad",
        source: r#"// A twisted, fluted vase built from a 2D profile
$fn = 96;

// Total height
height = 92; // [40:160]
// Twist in degrees
twist = 180; // [-360:15:360]
// Vertical slices
slices = 72; // [12:2:120]
// Top scale
top_scale = 0.55; // [0.25:0.05:1.2]

linear_extrude(height = height, twist = twist, slices = slices, scale = top_scale)
    offset(r = 2.5)
        offset(delta = -2.5)
            polygon(points = [
                for (a = [0 : 15 : 345])
                    let(r = 27 + 5 * sin(a * 3))
                    [r * cos(a), r * sin(a)]
            ]);
"#,
    },
    Example {
        name: "Menger sponge",
        file: "menger.scad",
        source: r#"// Recursive Menger sponge
$fn = 8;

// Edge length
size = 66; // [27:3:99]
// Recursion level
level = 2; // [1:1:2]

module sponge(s, l) {
    if (l == 0) {
        cube(s, center = true);
    } else {
        d = s / 3;
        for (x = [-1 : 1], y = [-1 : 1], z = [-1 : 1])
            if (abs(x) + abs(y) + abs(z) > 1)
                translate([x * d, y * d, z * d])
                    sponge(d, l - 1);
    }
}

sponge(size, level);
"#,
    },
    Example {
        name: "Parametric gear",
        file: "gear.scad",
        source: r#"// A spur gear with a keyed bore and lightening holes
$fn = 64;

// Number of teeth
teeth = 14; // [8:1:24]
// Pitch radius
radius = 28; // [16:1:48]
// Gear thickness
thickness = 9; // [3:0.5:18]
// Bore diameter
bore = 9; // [4:0.5:18]

module gear() {
    linear_extrude(height = thickness, center = true)
        difference() {
            union() {
                circle(r = radius);
                for (i = [0 : teeth - 1])
                    rotate(i * 360 / teeth)
                        translate([radius, 0])
                            square([7, 7.5], center = true);
                circle(r = radius * 0.72);
            }
            circle(d = bore);
            // Lightening holes
            if (radius > 24)
                for (i = [0 : 4])
                    rotate(i * 72 + 36)
                        translate([radius * 0.48, 0])
                            circle(r = radius * 0.13);
            // Keyway
            translate([bore / 2 + 2, 0])
                square([4, 3.2], center = true);
        }
}

gear();
"#,
    },
    Example {
        name: "2D rounded plate (SVG)",
        file: "plate2d.scad",
        source: r#"// A flat plate profile — export it as SVG or DXF
$fn = 64;

plate_w = 72; // [40:2:120]
plate_h = 44; // [24:2:90]
corner = 8; // [0:0.5:18]

difference() {
    offset(r = corner)
        offset(delta = -corner)
            square([plate_w, plate_h], center = true);

    // Central bearing hole
    circle(r = 9);

    // Mounting holes
    for (x = [-1, 1], y = [-1, 1])
        translate([x * (plate_w / 2 - 9), y * (plate_h / 2 - 9)])
            circle(r = 3.2);

    // Decorative slot
    hull() {
        translate([-12, 0]) circle(r = 3);
        translate([12, 0]) circle(r = 3);
    }
}
"#,
    },
];
