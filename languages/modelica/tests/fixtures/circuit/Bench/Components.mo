within Bench;
package Components
  import Bench.Interfaces.Pin;

  partial model PartialLaw
    input Real current(unit = "A");
    output Real voltage(unit = "V");
    parameter Real resistance(unit = "Ohm") = 3;
  end PartialLaw;

  model LinearLaw
    extends PartialLaw;
  equation
    voltage = resistance * current;
  end LinearLaw;

  model Resistor
    replaceable model Law = LinearLaw constrainedby PartialLaw;
    Pin p, n;
    parameter Real resistance(unit = "Ohm") = 3;
  protected
    Law law(resistance = resistance);
  equation
    p.current + n.current = 0;
    law.current = p.current;
    p.voltage - n.voltage = law.voltage;
  end Resistor;

  model VoltageSource
    Pin p, n;
    parameter Real voltage(unit = "V") = 12;
  equation
    p.current + n.current = 0;
    p.voltage - n.voltage = voltage;
  end VoltageSource;

  model Ground
    Pin pin;
  equation
    pin.voltage = 0;
  end Ground;
end Components;
