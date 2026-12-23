// A flat plate profile — export it as SVG or DXF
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
