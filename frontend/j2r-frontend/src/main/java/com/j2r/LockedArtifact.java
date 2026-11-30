package com.j2r;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.jar.Attributes;
import java.util.jar.JarFile;
import org.w3c.dom.Element;

record LockedArtifact(String coordinate, String sha256, Path jar, String scope) {
    private static final String LOCK = "j2r-dependencies.lock";

    static List<LockedArtifact> resolve(Path root, Element dependencies) throws IOException {
        if (dependencies == null) return List.of();
        if (!Files.isRegularFile(root.resolve(LOCK))) {
            throw Project.invalid("dependencies require a SHA-256 lock file", LOCK);
        }
        var checksums = new HashMap<String, String>();
        for (String line : Files.readAllLines(root.resolve(LOCK))) {
            if (line.isBlank()) continue;
            String[] parts = line.strip().split("\\s+");
            if (parts.length != 2 || !parts[1].matches("[0-9a-f]{64}")
                    || checksums.putIfAbsent(parts[0], parts[1]) != null) {
                throw Project.invalid("expected unique coordinate and lowercase SHA-256 pairs", LOCK);
            }
        }
        Path repository = repository();
        var artifacts = new ArrayList<LockedArtifact>();
        var modules = new java.util.HashSet<String>();
        for (var node = dependencies.getFirstChild(); node != null; node = node.getNextSibling()) {
            if (!(node instanceof Element dependency)) continue;
            if (!"dependency".equals(dependency.getLocalName())
                    || !dependencies.getNamespaceURI().equals(dependency.getNamespaceURI())) {
                throw Project.invalid("expected a Maven dependency element", "pom.xml");
            }
            var fields = Project.fields(dependency, List.of("groupId", "artifactId", "version"));
            String group = Project.value(fields.get("groupId"));
            String name = Project.value(fields.get("artifactId"));
            String version = Project.value(fields.get("version"));
            if (!group.matches("[A-Za-z0-9_-]+(\\.[A-Za-z0-9_-]+)*")
                    || !name.matches("[A-Za-z0-9][A-Za-z0-9_.-]*")
                    || !version.matches("[0-9][A-Za-z0-9_.-]*")
                    || version.toUpperCase(java.util.Locale.ROOT).endsWith("-SNAPSHOT")
                    || !modules.add(group + ":" + name)) {
                throw Project.invalid("expected unique, literal Maven release coordinates", "pom.xml");
            }
            String coordinate = group + ":" + name + ":" + version;
            String expected = checksums.remove(coordinate);
            if (expected == null) throw Project.invalid("missing lock for " + coordinate, LOCK);
            Path jar = repository.resolve(group.replace('.', '/')).resolve(name).resolve(version)
                .resolve(name + "-" + version + ".jar");
            if (!Files.isRegularFile(jar)) throw Project.invalid("missing local artifact " + coordinate, LOCK);
            var artifact = read(coordinate, jar, "compile");
            if (!expected.equals(artifact.sha256())) {
                throw Project.invalid("SHA-256 mismatch for " + coordinate, LOCK);
            }
            artifacts.add(artifact);
        }
        if (!checksums.isEmpty()) throw Project.invalid("lock contains undeclared coordinates", LOCK);
        return List.copyOf(artifacts);
    }

    static Path repository() {
        return Path.of(System.getProperty("maven.repo.local",
            Path.of(System.getProperty("user.home"), ".m2", "repository").toString()));
    }

    boolean onCompileClasspath() {
        return "compile".equals(scope) || "provided".equals(scope);
    }

    static LockedArtifact read(String coordinate, Path jar, String scope) throws IOException {
        String hash = checksum(jar);
        try (var archive = new JarFile(jar.toFile(), false)) {
            var manifest = archive.getManifest();
            if (manifest != null && manifest.getMainAttributes().containsKey(Attributes.Name.CLASS_PATH)) {
                throw Project.invalid("JAR manifest Class-Path is unsupported for " + coordinate, LOCK);
            }
        }
        return new LockedArtifact(coordinate, hash, jar.toAbsolutePath(), scope);
    }

    private static String checksum(Path jar) throws IOException {
        try (var stream = new DigestInputStream(Files.newInputStream(jar), MessageDigest.getInstance("SHA-256"))) {
            stream.transferTo(java.io.OutputStream.nullOutputStream());
            return HexFormat.of().formatHex(stream.getMessageDigest().digest());
        } catch (NoSuchAlgorithmException error) {
            throw new IllegalStateException("SHA-256 unavailable", error);
        }
    }
}
