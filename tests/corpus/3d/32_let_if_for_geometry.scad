for (i = [0 : 4]) {
    let (x = i * 8 - 16, h = (i % 2 == 0) ? 10 : 4)
        translate([x, 0, 0]) cube([5, 5, h]);
}
