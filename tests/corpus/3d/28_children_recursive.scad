module tree(h, level) {
    cylinder(h = h, r1 = 0.9, r2 = 0.55, $fn = 10);
    if (level > 0) {
        translate([0, 0, h * 0.8]) {
            rotate([22, 0, 0]) tree(h * 0.62, level - 1);
            rotate([-22, 0, 0]) tree(h * 0.62, level - 1);
            rotate([0, 22, 60]) tree(h * 0.55, level - 1);
        }
    }
}
tree(14, 2);
