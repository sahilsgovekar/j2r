package pilot;

import org.springframework.web.bind.annotation.GetMapping;

public class Price {
    public static int total(int subtotal, int fee) {
        return subtotal + fee;
    }
}
