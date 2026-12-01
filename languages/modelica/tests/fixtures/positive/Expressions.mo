// A Unicode comment, é and λ.
/* A separate block comment. */
model Expressions
  record Pair
    Real a;
    Real b;
  end Pair;
  function scale
    input Real x;
    input Real y = 2;
    output Real z;
  algorithm
    z := x*y;
  end scale;

  parameter Real x = 13.;
  parameter Real 'x' = .13E+2;
  parameter Real 'has space' = 1e-2;
  parameter Real 'question\?' = 4;
  parameter Real textKey = 'question?';
  parameter Real _identifier2 = 0;
  parameter Integer magnitude = 18446744073709551615;
  parameter String text = "Unicode λ, escapes: \' \" \? \\ \a \b \f \n \r \t \v";
  parameter String multiline = "first
second";
  parameter Boolean logic = not x <= 1 and x >= 0 or x <> 2 and x == 3;
  parameter Real arithmetic = -x ^ 2 + y * 3 / 2 - 1;
  parameter Real binaryMinus = 1.-2;
  parameter Real comparison = if x < y then 1 elseif y > 2 then 3 else 5;
  parameter Real y = +2;
  parameter Real vector[3] = {1, 2, 3};
  parameter Real squares[3] = {i^2 for i in 1:3};
  parameter Real matrix[2,2] = [1, 2; 3, 4];
  parameter Real dotted[3] = vector .+ vector .- vector .* vector ./ vector .^ vector;
  parameter Real row[2] = matrix[1,:];
  parameter Real sample = vector[end];
  parameter Real selected = (Pair(2, 3)).b;
  parameter Real selectedIndex = (ones(2))[1];
  parameter Real sumRange = sum(i for i in 1:2:5);
  parameter Real usingNamed = scale(x = 1, y = 3);
  parameter Real usingMixed = scale(2, y = 4);
  parameter Real higherA = useClosure(function scale(y = 3), 1);
  parameter Real higherB = useClosure(1, function scale(), y = function scale(y = 3));
  parameter Real qualified = .Expressions.x;
  Pair items[2];
  Real dereference = items[1].a;
  Real multidimensional = items[1].a[:,end];
  annotation(__Feature(x = true, nested(a = der(time, 2), b = der(items[1].a), c = (time))));
end Expressions;
