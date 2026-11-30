package com.j2r;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Properties;
import org.apache.maven.model.Parent;
import org.apache.maven.model.Repository;
import org.apache.maven.model.building.DefaultModelBuilderFactory;
import org.apache.maven.model.building.DefaultModelBuildingRequest;
import org.apache.maven.model.building.ModelBuildingException;
import org.apache.maven.model.building.ModelSource;
import org.apache.maven.model.building.StringModelSource;
import org.apache.maven.model.resolution.ModelResolver;
import org.apache.maven.model.resolution.UnresolvableModelException;
import org.apache.maven.repository.internal.MavenRepositorySystemUtils;
import org.eclipse.aether.DefaultRepositorySystemSession;
import org.eclipse.aether.RepositoryException;
import org.eclipse.aether.RepositorySystem;
import org.eclipse.aether.artifact.ArtifactTypeRegistry;
import org.eclipse.aether.artifact.DefaultArtifact;
import org.eclipse.aether.artifact.DefaultArtifactType;
import org.eclipse.aether.collection.CollectRequest;
import org.eclipse.aether.connector.basic.BasicRepositoryConnectorFactory;
import org.eclipse.aether.graph.Dependency;
import org.eclipse.aether.graph.Exclusion;
import org.eclipse.aether.repository.LocalRepository;
import org.eclipse.aether.resolution.ArtifactRequest;
import org.eclipse.aether.resolution.DependencyRequest;
import org.eclipse.aether.spi.connector.RepositoryConnectorFactory;
import org.eclipse.aether.util.repository.SimpleArtifactDescriptorPolicy;

final class EffectiveMaven {
    static final String LOCK = "j2r-maven.lock";
    private static final String HEADER = "j2r-maven-lock-v1";
    private static final String POM = "pom.xml";

    static List<LockedArtifact> verify(Path root) throws IOException {
        Path lock = root.resolve(LOCK);
        if (!Files.isRegularFile(lock)) {
            throw Project.invalid("effective POM requires a reviewed " + LOCK, LOCK);
        }
        var artifacts = resolve(root);
        if (!Files.readAllLines(lock).equals(entries(artifacts))) {
            throw Project.invalid("effective dependency coordinates, order or checksums differ from the lock", LOCK);
        }
        return artifacts;
    }

    static List<String> entries(List<LockedArtifact> artifacts) {
        var lines = new ArrayList<String>();
        lines.add(HEADER);
        for (var artifact : artifacts) lines.add(artifact.scope() + " " + artifact.coordinate() + " " + artifact.sha256());
        return lines;
    }

    static List<LockedArtifact> resolve(Path root) throws IOException {
        // Use the same XML preflight as the scanner before handing the root model to Maven.
        Project.readPom(root.resolve(POM));
        var locator = MavenRepositorySystemUtils.newServiceLocator();
        locator.addService(RepositoryConnectorFactory.class, BasicRepositoryConnectorFactory.class);
        var system = locator.getService(RepositorySystem.class);
        if (system == null) throw Project.invalid("cannot initialize Maven Resolver", POM);
        try {
            return resolve(root, system);
        } catch (ModelBuildingException | RepositoryException error) {
            throw Project.invalid("offline Maven resolution failed: " + error.getMessage(), POM);
        } finally {
            system.shutdown();
        }
    }

    private static List<LockedArtifact> resolve(Path root, RepositorySystem system)
            throws IOException, ModelBuildingException, RepositoryException {
        var environment = new Properties();
        for (String key : List.of("java.version", "os.name", "os.arch", "os.version")) {
            environment.setProperty(key, System.getProperty(key));
        }
        var session = MavenRepositorySystemUtils.newSession()
            .setSystemProperties(environment)
            .setOffline(true)
            .setIgnoreArtifactDescriptorRepositories(true)
            .setArtifactDescriptorPolicy(new SimpleArtifactDescriptorPolicy(false, false));
        session.setLocalRepositoryManager(system.newLocalRepositoryManager(session,
            new LocalRepository(LockedArtifact.repository().toAbsolutePath().toFile(), "simple")));
        session.setReadOnly();

        var source = new StringModelSource(Files.readString(root.resolve(POM)), POM);
        var request = new DefaultModelBuildingRequest()
            .setModelSource(source)
            .setSystemProperties(environment)
            .setModelResolver(new OfflineModels(system, session))
            .setProcessPlugins(false);
        var model = new DefaultModelBuilderFactory().newInstance().build(request).getEffectiveModel();
        if (!"jar".equals(model.getPackaging()) || !model.getModules().isEmpty()
                || !"21".equals(model.getProperties().getProperty("maven.compiler.release"))) {
            throw Project.invalid("expected a single Java 21 Maven JAR project", POM);
        }
        String sourceDirectory = model.getBuild().getSourceDirectory();
        if (!List.of("src/main/java", "${basedir}/src/main/java",
                "${project.basedir}/src/main/java").contains(sourceDirectory)) {
            throw Project.invalid("expected the conventional Maven src/main/java directory", POM);
        }
        if (!model.getBuild().getExtensions().isEmpty()
                || model.getBuild().getPlugins().stream().anyMatch(org.apache.maven.model.Plugin::isExtensions)) {
            throw Project.invalid("Maven build extensions are outside this profile", POM);
        }

        var collect = new CollectRequest();
        var types = session.getArtifactTypeRegistry();
        for (var dependency : model.getDependencies()) {
            switch (dependency.getScope() == null ? "compile" : dependency.getScope()) {
                case "test" -> { }
                case "compile", "runtime", "provided" -> {
                    requireRelease(dependency.getGroupId(), dependency.getArtifactId(), dependency.getVersion());
                    collect.addDependency(convert(dependency, types));
                }
                default -> throw Project.invalid("unsupported dependency scope " + dependency.getScope(), POM);
            }
        }
        if (model.getDependencyManagement() != null) {
            for (var dependency : model.getDependencyManagement().getDependencies()) {
                collect.addManagedDependency(convert(dependency, types));
            }
        }

        var classpathScopes = java.util.Set.of("compile", "runtime", "provided");
        var result = system.resolveDependencies(session, new DependencyRequest(collect,
            (node, parents) -> node.getDependency() == null || classpathScopes.contains(node.getDependency().getScope())));

        var artifacts = new LinkedHashMap<String, LockedArtifact>();
        for (var item : result.getArtifactResults()) {
            var artifact = item.getArtifact();
            requireRelease(artifact.getGroupId(), artifact.getArtifactId(), artifact.getVersion());
            if (artifact.isSnapshot()) {
                throw Project.invalid("snapshot artifacts are outside the effective Maven profile: " + artifact, POM);
            }
            if (!"jar".equals(artifact.getExtension()) || !artifact.getClassifier().isEmpty()) {
                throw Project.invalid("expected an unclassified JAR in the resolved compile and runtime graph: " + artifact, POM);
            }
            String coordinate = artifact.getGroupId() + ":" + artifact.getArtifactId() + ":" + artifact.getVersion();
            if (!artifacts.containsKey(coordinate)) {
                artifacts.put(coordinate, LockedArtifact.read(coordinate, artifact.getFile().toPath(),
                    item.getRequest().getDependencyNode().getDependency().getScope()));
            }
        }
        return List.copyOf(artifacts.values());
    }

    private static Dependency convert(org.apache.maven.model.Dependency dependency, ArtifactTypeRegistry types) {
        String type = dependency.getType() == null ? "jar" : dependency.getType();
        var artifactType = types.get(type);
        if (artifactType == null) artifactType = new DefaultArtifactType(type);
        var artifact = new DefaultArtifact(dependency.getGroupId(), dependency.getArtifactId(),
            dependency.getClassifier(), null, dependency.getVersion(), artifactType);
        var exclusions = dependency.getExclusions().stream()
            .map(exclusion -> new Exclusion(exclusion.getGroupId(), exclusion.getArtifactId(), "*", "*")).toList();
        return new Dependency(artifact, dependency.getScope(), dependency.isOptional(), exclusions);
    }

    private static void requireRelease(String group, String artifact, String version) {
        if (group == null || !group.matches("[A-Za-z0-9_-]+(\\.[A-Za-z0-9_-]+)*")
                || artifact == null || !artifact.matches("[A-Za-z0-9][A-Za-z0-9_.-]*")
                || version == null || !version.matches("[0-9][A-Za-z0-9_.-]*")
                || version.toUpperCase(java.util.Locale.ROOT).endsWith("-SNAPSHOT")) {
            throw Project.invalid("expected fixed release coordinates for " + group + ":" + artifact + ":" + version, POM);
        }
    }

    private record OfflineModels(RepositorySystem system, DefaultRepositorySystemSession session)
            implements ModelResolver {
        @Override
        public ModelSource resolveModel(String group, String artifact, String version)
                throws UnresolvableModelException {
            requireRelease(group, artifact, version);
            var request = new ArtifactRequest(new DefaultArtifact(group, artifact, "pom", version), List.of(), null);
            try {
                var path = system.resolveArtifact(session, request).getArtifact().getFile().toPath();
                return new StringModelSource(Files.readString(path), group + ":" + artifact + ":" + version);
            } catch (RepositoryException | IOException error) {
                throw new UnresolvableModelException(error, group, artifact, version);
            }
        }

        @Override
        public ModelSource resolveModel(Parent parent) throws UnresolvableModelException {
            return resolveModel(parent.getGroupId(), parent.getArtifactId(), parent.getVersion());
        }

        @Override
        public ModelSource resolveModel(org.apache.maven.model.Dependency dependency) throws UnresolvableModelException {
            return resolveModel(dependency.getGroupId(), dependency.getArtifactId(), dependency.getVersion());
        }

        @Override public void addRepository(Repository repository) {}
        @Override public void addRepository(Repository repository, boolean replace) {}
        @Override public ModelResolver newCopy() { return this; }
    }
}
