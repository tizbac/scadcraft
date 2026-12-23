// A twisted, fluted vase built from a 2D profile
$fn = 96;

// Total height
height = 92; // [40:160]
// Twist in degrees
twist = 180; // [-360:15:360]
// Vertical slices
slices = 72; // [12:2:120]
// Top scale
top_scale = 0.55; // [0.25:0.05:1.2]

linear_extrude(height = height, twist = twist, slices = slices, scale = top_scale)
    offset(r = 2.5)
        offset(delta = -2.5)
            polygon(points = [
                for (a = [0 : 15 : 345])
                    let(r = 27 + 5 * sin(a * 3))
                    [r * cos(a), r * sin(a)]
            ]);
