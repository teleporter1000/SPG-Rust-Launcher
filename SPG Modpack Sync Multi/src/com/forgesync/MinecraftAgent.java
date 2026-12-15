package com.forgesync;

import java.lang.instrument.Instrumentation;

/** Punto de entrada del jar para Minecraft Launcher (oficial). */
public final class MinecraftAgent {
    private MinecraftAgent() {}

    public static void premain(String args, Instrumentation inst) {
        Agent.premain(Launcher.MINECRAFT);
    }

    public static void main(String[] args) {
        Agent.main(Launcher.MINECRAFT, args);
    }
}
