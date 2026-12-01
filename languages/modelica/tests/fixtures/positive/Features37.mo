within;
model Features37
  parameter Real distance(unit = "m") = 40'cm';
  parameter Real spacedUnit(unit = "m") = 40 /* separated tokens */ 'cm';
  parameter Real velocity(unit = "m/s") = -1.5e1'm/s';
  parameter Real fractionalUnit(unit = "m(1/2)") = 2'm(1/2)';
  Real position;
  Real acceleration;
  discrete Integer sampled;
  Clock base = Clock(0.1);
  Clock slower = subSample(base, 2);
  model Active
    output Real state = 1;
  end Active;
  model Idle
    output Real state = 0;
  end Idle;
  Active active;
  Idle idle;
equation
  acceleration = nthRoot(8, 3);
  when slower then
    sampled = previous(sampled) + 1;
  end when;
  initialState(active);
  transition(active, idle, time > 1);
algorithm
  der(position) := velocity;
  annotation(
    License = "modelica:/Features37/Resources/Licenses/fixture.txt",
    __Conformance(data = pure(identity(time))),
    Documentation(
      info = "<html><p>Source fixture</p></html>",
      figures = {Figure(caption = "Final position: %{position}",
        plots = {Plot(curves = {Curve(x = time, y = der(position, 2))})})}));
end Features37;
