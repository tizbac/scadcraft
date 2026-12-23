linear_extrude(height = 6)
    difference() {
        square([20, 14], center = true);
        circle(r = 4, $fn = 32);
    }
