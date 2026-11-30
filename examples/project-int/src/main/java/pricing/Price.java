package pricing;

public class Price {
    public static int adjust(int subtotal) {
        return subtotal - 1;
    }

    public static int addFee(int subtotal, int fee) {
        return subtotal - fee;
    }
}
