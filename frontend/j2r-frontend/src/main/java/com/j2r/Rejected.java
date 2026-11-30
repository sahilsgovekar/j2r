package com.j2r;

final class Rejected extends RuntimeException {
    Rejected(String code, String path, int line, int column, String message) {
        super("%s %s:%d:%d %s".formatted(code, path, line, column, message.replaceAll("\\R", " ")));
    }
}
