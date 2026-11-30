package com.j2r;

import static org.junit.jupiter.api.Assertions.*;

import com.j2r.ir.v1.Application;
import com.j2r.ir.v1.Binary;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class AnalyzerTest {
    @TempDir Path root;

    @Test
    void resolvesParameterReferencesAndRoundTripsWithLocations() throws IOException {
        var project = project("return rhs - lhs;");
        var app = Analyzer.analyze(project);
        assertEquals(app, Application.parseFrom(app.toByteArray()));
        assertArrayEquals(app.toByteArray(), Analyzer.analyze(project).toByteArray());
        assertEquals("pilot.Example", app.getClassName());
        assertEquals(21, app.getJavaVersion());
        var expr = app.getMethods(0).getIntResult();
        assertEquals(Binary.Operator.SUBTRACT, expr.getBinary().getOperator());
        assertEquals(1, expr.getBinary().getLeft().getParameterIndex());
        assertEquals(0, expr.getBinary().getRight().getParameterIndex());
        assertEquals("src/main/java/pilot/Example.java", expr.getLocation().getPath());
        assertEquals(4, expr.getLocation().getLine());
        assertEquals(12, expr.getLocation().getColumn());
    }

    @Test
    void rejectsUnsupportedArithmetic() throws IOException {
        var project = project("return lhs * rhs;");
        var error = assertThrows(Rejected.class, () -> Analyzer.analyze(project));
        assertTrue(error.getMessage().startsWith("J2R-E201 src/main/java/pilot/Example.java:4:12"));
    }

    @Test
    void rejectsUnresolvedName() throws IOException {
        var project = project("return missing;");
        var error = assertThrows(Rejected.class, () -> Analyzer.analyze(project));
        assertTrue(error.getMessage().startsWith("J2R-E101 src/main/java/pilot/Example.java:4:12"));
    }

    @Test
    void rejectsDependenciesWithoutLock() throws IOException {
        project("return lhs;");
        Path pom = root.resolve("pom.xml");
        Files.writeString(pom, Files.readString(pom).replace("</project>", "<dependencies/></project>"));
        var error = assertThrows(Rejected.class, () -> Project.scan(root));
        assertTrue(error.getMessage().startsWith("J2R-E301 j2r-dependencies.lock:1:1"));
    }

    @Test
    void resolvesConsolePrintAndPreservesDecodedText() throws IOException {
        var project = console("System.out.println(\"a\\tb\");");
        var app = Analyzer.analyze(project);
        assertEquals(app, Application.parseFrom(app.toByteArray()));
        assertEquals("console-v1", app.getProfile());
        assertEquals("a\tb", app.getConsoleMain().getLines(0).getText());
        assertEquals(4, app.getConsoleMain().getLines(0).getLocation().getLine());
    }

    @Test
    void rejectsUnpairedSurrogateBeforeSerialization() throws IOException {
        var project = console("System.out.println(\"\\uD800\");");
        var error = assertThrows(Rejected.class, () -> Analyzer.analyze(project));
        assertTrue(error.getMessage().contains("unpaired UTF-16 surrogate"));
    }

    @Test
    void resolvesStaticOverloadByDeclarationBinding() throws IOException {
        var project = project("return lhs;");
        Files.writeString(project.source(), """
            package pilot;
            public class Example {
              public static int adjust(int x) { return x; }
              public static int adjust(int x, int y) { return x - y; }
              public static int result(int x) { return adjust(x, 1); }
            }
            """);
        var app = Analyzer.analyze(project);
        assertEquals("static-int-v1", app.getProfile());
        var call = app.getMethods(2).getIntResult().getStaticCall();
        assertTrue(call.hasMethodIndex());
        assertEquals(1, call.getMethodIndex());
        assertEquals(2, call.getArgumentsCount());
    }

    private Project console(String statement) throws IOException {
        var project = project("return lhs;");
        Files.writeString(project.source(), """
            package pilot;
            public class Example {
              public static void main(String[] args) {
                %s
              }
            }
            """.formatted(statement));
        return project;
    }

    private Project project(String statement) throws IOException {
        Files.writeString(root.resolve("pom.xml"), """
            <project xmlns="http://maven.apache.org/POM/4.0.0">
              <modelVersion>4.0.0</modelVersion>
              <groupId>pilot</groupId><artifactId>test</artifactId><version>1</version>
              <properties><maven.compiler.release>21</maven.compiler.release></properties>
            </project>
            """);
        Path sources = Files.createDirectories(root.resolve("src/main/java/pilot"));
        Files.writeString(sources.resolve("Example.java"), """
            package pilot;
            public class Example {
              public int evaluate(int lhs, int rhs) {
                %s
              }
            }
            """.formatted(statement));
        return Project.scan(root);
    }
}
