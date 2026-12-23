// Recursive Menger sponge
$fn = 8;

// Edge length
size = 66; // [27:3:99]
// Recursion level
level = 2; // [1:1:2]

module sponge(s, l) {
    if (l == 0) {
        cube(s, center = true);
    } else {
        d = s / 3;
        for (x = [-1 : 1], y = [-1 : 1], z = [-1 : 1])
            if (abs(x) + abs(y) + abs(z) > 1)
                translate([x * d, y * d, z * d])
                    sponge(d, l - 1);
    }
}

sponge(size, level);
