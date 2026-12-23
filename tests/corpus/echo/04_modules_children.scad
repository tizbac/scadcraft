module wrapper(scale_by = 1) {
    echo("wrapper", scale_by, $children);
    for (i = [0 : $children - 1]) children(i);
}
wrapper(2) {
    echo("a", $parent_modules);
    echo("b");
}
