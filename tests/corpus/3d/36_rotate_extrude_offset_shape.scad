rotate_extrude($fn = 64)
    translate([18, 0])
        offset(r = 2, $fn = 16)
            offset(delta = -2)
                square([8, 10], center = true);
