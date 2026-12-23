difference() {
    union() {
        cube([30, 8, 8], center = true);
        translate([10, 0, 0]) cube([8, 20, 8], center = true);
    }
    cylinder(h = 12, r = 2.5, center = true, $fn = 24);
    rotate([90, 0, 0]) cylinder(h = 28, r = 1.6, center = true, $fn = 20);
}
