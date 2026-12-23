linear_extrude(height = 6)
    projection(cut = true)
        translate([0, 0, -4])
            sphere(r = 9, $fn = 32);
