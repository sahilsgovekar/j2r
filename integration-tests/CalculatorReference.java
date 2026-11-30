import example.Calculator;

public class CalculatorReference {
    public static void main(String[] args) {
        var calculator = new Calculator();
        int a = Integer.parseInt(args[1]);
        int b = Integer.parseInt(args[2]);
        System.out.println(switch (args[0]) {
            case "add" -> calculator.add(a, b);
            case "subtract" -> calculator.subtract(a, b);
            default -> throw new IllegalArgumentException(args[0]);
        });
    }
}
