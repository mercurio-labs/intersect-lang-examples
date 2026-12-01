within Bench;
model Loop
  import Device = Bench.Components;
  Device.VoltageSource source;
  Device.Resistor load(redeclare model Law = Device.LinearLaw, resistance = 6);
  Device.Ground ground;
equation
  connect(source.p, load.p)
    annotation(Line(points = {{-20, 0}, {20, 0}}, color = {0, 0, 255}));
  connect(load.n, source.n);
  connect(source.n, ground.pin);
  annotation(experiment(StopTime = 1), __Bench(layout(revision = 2)));
end Loop;
