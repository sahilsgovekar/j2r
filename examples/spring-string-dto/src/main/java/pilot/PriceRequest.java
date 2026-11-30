package pilot;

import jakarta.validation.constraints.Positive;
import jakarta.validation.constraints.Min;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.Size;

public record PriceRequest(
    @Positive int id,
    @Min(0) int subtotal,
    @Min(0) int fee,
    @NotBlank @Size(min = 1, max = 12) String name,
    @Size(max = 20) String note
) {}
