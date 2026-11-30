package com.j2r;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.ParserConfigurationException;
import org.w3c.dom.Element;
import org.xml.sax.SAXException;

record Project(Path root, Path sourceRoot, List<Path> sources, List<LockedArtifact> artifacts) {
    Path source() { return sources.getFirst(); }
    static Project scan(Path input) throws IOException {
        Path root = input.toAbsolutePath().normalize();
        Path pom = root.resolve("pom.xml");
        List<LockedArtifact> artifacts;
        var model = readPom(pom);
        if (Files.exists(root.resolve(EffectiveMaven.LOCK))
                || model.getElementsByTagNameNS(model.getNamespaceURI(), "parent").getLength() > 0
                || model.getElementsByTagNameNS(model.getNamespaceURI(), "dependencyManagement").getLength() > 0) {
            if (Files.exists(root.resolve("j2r-dependencies.lock"))) {
                throw invalid("choose one Maven lock format", EffectiveMaven.LOCK);
            }
            artifacts = EffectiveMaven.verify(root);
        } else {
            var fields = fields(model, List.of("modelVersion", "groupId", "artifactId", "version", "properties", "dependencies"));
            if (fields.size() - (fields.containsKey("dependencies") ? 1 : 0) != 5 || !"4.0.0".equals(value(fields.get("modelVersion")))) {
                throw invalid("expected a minimal Maven 4.0.0 POM", "pom.xml");
            }
            String releaseTag = "maven.compiler.release";
            var properties = fields(fields.get("properties"), List.of(releaseTag));
            if (!"21".equals(value(properties.get(releaseTag)))) {
                throw invalid("expected project coordinates and maven.compiler.release=21", "pom.xml");
            }
            for (String coordinate : List.of("groupId", "artifactId", "version")) {
                if (!value(fields.get(coordinate)).matches("[A-Za-z0-9_.-]+")) {
                    throw invalid("expected literal Maven coordinates", "pom.xml");
                }
            }
            artifacts = LockedArtifact.resolve(root, fields.get("dependencies"));
        }

        Path sources = root.resolve("src/main/java");
        if (!Files.isDirectory(sources) || !sources.toRealPath().startsWith(root.toRealPath())) {
            throw invalid("expected a production source directory inside the project", "src/main/java");
        }
        if (Files.exists(root.resolve("src/main/resources"))) {
            throw invalid("production resources are outside the current profiles", "src/main/resources");
        }
        try (var paths = Files.walk(sources)) {
            var entries = paths.toList();
            for (Path path : entries) {
                if (Files.isSymbolicLink(path)) {
                    throw invalid("symbolic links in sources are unsupported", root.relativize(path).toString());
                }
            }
            var java = entries.stream()
                .filter(path -> Files.isRegularFile(path) && path.toString().endsWith(".java")).sorted().toList();
            if (java.isEmpty()) {
                throw invalid("expected at least one production Java file", "src/main/java");
            }
            return new Project(root, sources, java, artifacts);
        }
    }

    static Element readPom(Path pom) {
        try {
            var factory = DocumentBuilderFactory.newInstance();
            factory.setNamespaceAware(true);
            factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            factory.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
            var model = factory.newDocumentBuilder().parse(pom.toFile()).getDocumentElement();
            if (!"project".equals(model.getLocalName())
                    || !"http://maven.apache.org/POM/4.0.0".equals(model.getNamespaceURI())) {
                throw invalid("expected a Maven 4.0.0 project", "pom.xml");
            }
            return model;
        } catch (ParserConfigurationException | SAXException | IOException error) {
            throw invalid("cannot read Maven project: " + error.getMessage(), "pom.xml");
        }
    }

    static java.util.Map<String, Element> fields(Element parent, List<String> allowed) {
        var result = new java.util.HashMap<String, Element>();
        for (var node = parent.getFirstChild(); node != null; node = node.getNextSibling()) {
            if (node instanceof Element child) {
                String name = child.getLocalName();
                if (!allowed.contains(name) || !parent.getNamespaceURI().equals(child.getNamespaceURI())
                        || result.putIfAbsent(name, child) != null) {
                    throw invalid("unsupported or duplicate Maven element " + child.getTagName(), "pom.xml");
                }
            }
        }
        return result;
    }

    static String value(Element element) {
        if (element == null) return "";
        fields(element, List.of());
        return element.getTextContent().strip();
    }

    static Rejected invalid(String message, String path) {
        return new Rejected("J2R-E301", path, 1, 1, message);
    }
}
