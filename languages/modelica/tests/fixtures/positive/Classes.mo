within;
encapsulated package Classes "Source " + "grammar"
  package Local
    type Left = Real;
    type Right = Integer;
  end Local;

  final type Axis = enumeration(x "horizontal", y annotation(__Color(rgb = {0, 1, 0})));
  type OpenAxis = enumeration(:);
  type EmptyAxis = enumeration();
  type Vector = Real[3](each final start = 0);
  block RealInput = input Real;
  block RealOutput = output Real;

  operator record ValueWithOperator
    Real value;
    encapsulated operator 'constructor'
      function fromReal
        import Classes.ValueWithOperator;
        input Real r;
        output ValueWithOperator v(value = r);
      end fromReal;
    end 'constructor';
  end ValueWithOperator;

  connector Port
    Real potential;
    flow Real flux;
  end Port;
  expandable connector Bus
  end Bus;
  connector StreamPort
    Real pressure;
    flow Real massFlow;
    stream Real enthalpy;
  end StreamPort;

  partial model Base
    replaceable model Cell = Child constrainedby Child;
    replaceable Child replaceableChild constrainedby Child;
    parameter Real p = 1;
    Port left, right;
  equation
    connect(left, right);
  end Base;

  model Child
    parameter Real gain = 1;
  end Child;

  model Extended
    import Alias = Classes.Local "named import";
    import Classes.Local.{Left, Right};
    import Classes.Local.*;
    import Classes.Local. *;
    extends Base(break replaceableChild, break connect(left, right), p = break)
      annotation(__Extension(version = 2));
    redeclare model extends Cell(gain = 2) "inherited replacement"
    end Cell;
    Child w[2](each final gain = 2), q() if enabled;
    parameter Boolean enabled = true;
    .Real[2] x[3];
  public
    inner outer Real shared;
  protected
    discrete Integer ticks;
    constant Integer n = 2;
  public
    Alias.Left variable;
  end Extended;

  model ComponentRedeclaration
    extends Base(
      redeclare final Child replaceableChild(gain = 2) "updated",
      redeclare replaceable model Cell = Child constrainedby Child(gain = 3),
      replaceable Child sibling constrainedby Child,
      left.potential(start = 0) = 2 "modified connector");
  end ComponentRedeclaration;

  pure function externalValue
    input Real x;
    output Real y;
    external "C" y = fixture_function(x) annotation(Include = "");
  end externalValue;

  impure function defaultExternal
    input Real x;
    external;
  end defaultExternal;

  function externalWithoutOutput
    input Real x;
    external "C" fixture_sink(x) annotation(Library = "fixture");
  end externalWithoutOutput;

  function external0
    external "C" fixture_empty();
  end external0;

  function slope = der(externalValue, x, x) "derivative declaration";
end Classes;
final class Standalone
end Standalone;
