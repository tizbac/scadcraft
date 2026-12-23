x = 10;
module show() { echo("module", x, $special); }
$special = "dynamic";
show();
if (true) {
    x = 20;
    echo("inner", x);
}
translate([5, 0, 0]) {
    $special = "child";
    echo("child", $special);
}
show();
