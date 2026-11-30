package com.j2r;

import com.j2r.ir.v1.IntConstraint;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.eclipse.jdt.core.dom.*;

final class SpringValidation {
    private static final String VALID = "jakarta.validation.Valid";
    private static final String PREFIX = "jakarta.validation.constraints.";

    static boolean checkClasspath(Project project) throws IOException {
        var actual = EffectiveMaven.entries(project.artifacts());
        for (String resource : List.of("/spring-http-profile/j2r-maven.lock",
                "/spring-validation-profile/j2r-maven.lock")) {
            try (var stream = SpringValidation.class.getResourceAsStream(resource)) {
                if (stream == null) throw new IOException("missing pinned Spring profile " + resource);
                var expected = new String(stream.readAllBytes(), StandardCharsets.UTF_8).lines().toList();
                if (expected.equals(actual)) return resource.equals("/spring-validation-profile/j2r-maven.lock");
            }
        }
        throw Project.invalid("Spring HTTP profiles require a pinned Spring Boot 3.5.8 dependency graph",
            EffectiveMaven.LOCK);
    }

    static boolean isValid(Annotation annotation) {
        var binding = annotation.resolveAnnotationBinding();
        return binding != null && !binding.isRecovered()
            && Analyzer.namedType(binding.getAnnotationType(), VALID)
            && binding.getDeclaredMemberValuePairs().length == 0;
    }

    static IntConstraint constraint(Analyzer analyzer, Annotation annotation) {
        var binding = annotation.resolveAnnotationBinding();
        if (binding == null || binding.isRecovered()) {
            throw unsupported(analyzer, annotation, "unresolved request constraint");
        }
        var kind = switch (binding.getAnnotationType().getQualifiedName()) {
            case PREFIX + "Min" -> IntConstraint.Kind.MIN;
            case PREFIX + "Max" -> IntConstraint.Kind.MAX;
            case PREFIX + "Positive" -> IntConstraint.Kind.POSITIVE;
            default -> throw unsupported(analyzer, annotation, "unsupported request constraint "
                + binding.getAnnotationType().getQualifiedName());
        };
        var ir = IntConstraint.newBuilder().setKind(kind).setLocation(analyzer.at(annotation));
        var pairs = binding.getDeclaredMemberValuePairs();
        if (kind == IntConstraint.Kind.POSITIVE && pairs.length == 0) return ir.build();
        if (kind != IntConstraint.Kind.POSITIVE && pairs.length == 1 && pairs[0].getName().equals("value")) {
            Object value = pairs[0].getValue();
            if (value instanceof Long || value instanceof Integer || value instanceof Short || value instanceof Byte) {
                return ir.setBound(((Number) value).longValue()).build();
            }
            if (value instanceof Character character) return ir.setBound(character).build();
        }
        throw unsupported(analyzer, annotation, "constraint supports only its default attributes and an integral bound");
    }

    private static Rejected unsupported(Analyzer analyzer, Annotation annotation, String message) {
        return analyzer.framework(annotation, "J2R-E404", message);
    }
}
