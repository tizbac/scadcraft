module ring(n = 4, r = 12) {
    for (i = [0 : n - 1]) rotate([0, 0, i * 360 / n]) translate([r, 0, 0]) children(0);
}
ring(6, 14) cube([4, 4, 6], center = true);
