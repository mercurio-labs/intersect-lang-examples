model Control
  Real x, y, z;
  Real values[2];
  discrete Integer state;
  parameter Boolean enabled = true;
  parameter Boolean other = false;
initial equation
  x = 1;
equation
  if enabled then
    y = 2;
  elseif other then
    y = 3;
  else
    y = 4;
  end if "conditional equation";
  for i in 1:2 loop
    values[i] = i;
  end for;
  for j loop
    values[j] = j;
  end for;
  when initial() then
    state = 1;
  elsewhen time > 1 then
    state = pre(state) + 1;
  end when;
  assert(x > 0, "x must be positive");
algorithm
  if enabled then
    z := 1;
  elseif other then
    z := 2;
  else
    z := 3;
  end if;
  for i in 1:2, j in 1:2 loop
    x := i * j;
  end for;
  while x > 0 loop
    x := x - 1;
    break "leave the loop";
  end while;
  when initial() then
    z := 0;
  elsewhen time > 2 then
    z := 1;
  end when;
  (x, , z) := outputs();
  (, x, ) := outputs();
  fixtureProcedure(x) annotation(__Tracking(flag = true));
initial algorithm
  z := 1;
end Control;

function outputs
  output Real first;
  output Real second;
  output Real third;
algorithm
  first := 1;
  second := 2;
  third := 3;
  return;
end outputs;

function fixtureProcedure
  input Real value;
algorithm
  assert(value >= 0, "nonnegative value");
end fixtureProcedure;
