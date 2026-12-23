hull() for (i = [0 : 4]) {
    translate([cos(i * 72) * 12, sin(i * 72) * 12, i % 2 * 3])
        sphere(r = 2, $fn = 12);
}
