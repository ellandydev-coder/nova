import java.nio.file.*;
import java.util.regex.*;

class PackageAndroid {
    public static void main(String[] args) throws Exception {
        Path out = Path.of(args[0]);
        String repo = System.getenv().getOrDefault("PROWAVE_REPO", "thelandy03-boop/nova");
        if (!repo.matches("[A-Za-z0-9-]+/[A-Za-z0-9_.-]+")) throw new IllegalArgumentException(repo);
        String cargo = Files.readString(Path.of("crates/prowave-app/Cargo.toml"));
        Matcher match = Pattern.compile("(?m)^version = \"([^\"]+)\"").matcher(cargo);
        if (!match.find()) throw new IllegalArgumentException("Missing app version");
        String version = System.getenv().getOrDefault("PROWAVE_VERSION", match.group(1));
        if (!version.matches("[0-9]{1,3}([.][0-9]{1,3}){2}")) throw new IllegalArgumentException(version);
        int code = 0;
        for (String n : version.split("[.]")) code = code * 1000 + Integer.parseInt(n);
        String xml = Files.readString(Path.of("crates/prowave-android/AndroidManifest.xml"));
        Files.writeString(out.resolve("AndroidManifest.xml"), xml.replace("versionCode=\"1\"", "versionCode=\"" + code + "\"")
            .replace("versionName=\"0.1.0\"", "versionName=\"" + version + "\""));
        Files.writeString(out.resolve("Build.java"), "package com.prowave.studio; class Build { static final String REPO = \"" + repo + "\"; }");
    }
}
