package pilot;

import jakarta.validation.constraints.Min;
import jakarta.validation.constraints.Max;
import jakarta.validation.constraints.Positive;

public record PriceRequest(
    @Positive int id,
    @Min(0) @Max(1000) int subtotal,
    @Min(value = 0) @Max(value = 100) int fee
) {}
