function fact(n) = n <= 1 ? 1 : n * fact(n - 1);
function sum_to(n, acc = 0) = n == 0 ? acc : sum_to(n - 1, acc + n);
echo(fact(6), sum_to(10));
echo([for (i = [0 : 4]) i * i]);
echo([for (i = [0 : 5]) if (i % 2 == 0) i]);
echo(len([1, 2, 3, 4]), concat([1, 2], [3]));
echo(min(3, 1, 2), max([4, 9, 2]));
