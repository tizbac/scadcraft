function petal_r(i) = 8 + 2 * sin(i * 45);
module petal(angle, r) {
    rotate([0, 0, angle]) translate([r, 0, 0]) cylinder(h = 3, r = 2.2, $fn = 16);
}
for (i = [0 : 7]) petal(i * 45, petal_r(i));
