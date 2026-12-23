hull() {
    translate([-10, 0, 0]) sphere(r = 4, $fn = 24);
    translate([10, 0, 0]) sphere(r = 4, $fn = 24);
    translate([0, 0, 12]) cube(4, center = true);
}
