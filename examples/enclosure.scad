/* [Enclosure] */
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
