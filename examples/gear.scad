// A spur gear with a keyed bore and lightening holes
$fn = 64;

// Number of teeth
teeth = 14; // [8:1:24]
// Pitch radius
radius = 28; // [16:1:48]
// Gear thickness
thickness = 9; // [3:0.5:18]
// Bore diameter
bore = 9; // [4:0.5:18]

module gear() {
    linear_extrude(height = thickness, center = true)
        difference() {
            union() {
                circle(r = radius);
                for (i = [0 : teeth - 1])
                    rotate(i * 360 / teeth)
                        translate([radius, 0])
                            square([7, 7.5], center = true);
                circle(r = radius * 0.72);
            }
            circle(d = bore);
            // Lightening holes
            if (radius > 24)
                for (i = [0 : 4])
                    rotate(i * 72 + 36)
                        translate([radius * 0.48, 0])
                            circle(r = radius * 0.13);
            // Keyway
            translate([bore / 2 + 2, 0])
                square([4, 3.2], center = true);
        }
}

gear();
