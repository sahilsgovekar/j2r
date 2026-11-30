package billing;

import pricing.Price;

public class Invoice {
    public static int total(int subtotal, int fee) {
        return addFee(Price.adjust(subtotal), fee);
    }

    public static int addFee(int subtotal, int fee) {
        return subtotal + fee;
    }
}
