package com.j2r;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

public final class Main {
    public static void main(String[] args) {
        if (args.length != 5 || !(args[0].equals("analyze") || args[0].equals("resolve"))
                || !args[1].equals("--project") || !args[3].equals("--output")) {
            System.err.println("usage: analyze --project PROJECT --output DIRECTORY | resolve --project PROJECT --output LOCK_FILE");
            System.exit(2);
        }
        try {
            if (args[0].equals("resolve")) {
                var artifacts = EffectiveMaven.resolve(Path.of(args[2]).toAbsolutePath().normalize());
                Files.writeString(Path.of(args[4]), String.join("\n", EffectiveMaven.entries(artifacts)) + "\n",
                    java.nio.file.StandardOpenOption.CREATE_NEW);
                System.out.println("Resolved " + artifacts.size() + " Maven JARs");
                return;
            }
            var ir = Analyzer.analyze(Project.scan(Path.of(args[2])));
            var directory = Files.createDirectories(Path.of(args[4]));
            var temporary = Files.createTempFile(directory, "application", ".tmp");
            try {
                Files.write(temporary, ir.toByteArray());
                Files.move(temporary, directory.resolve("application.ir.pb"),
                    StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } finally {
                Files.deleteIfExists(temporary);
            }
        } catch (Rejected | IOException error) {
            System.err.println(error instanceof Rejected ? error.getMessage() : "J2R-E102 " + error.getMessage());
            System.exit(1);
        }
    }
}
