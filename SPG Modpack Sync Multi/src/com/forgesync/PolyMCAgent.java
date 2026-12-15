package com.forgesync;

import java.lang.instrument.Instrumentation;

/** Punto de entrada del jar para PolyMC. */
public final class PolyMCAgent {
    private PolyMCAgent() {}

    public static void premain(String args, Instrumentation inst) {
        Agent.premain(Launcher.POLYMC);
    }

    public static void main(String[] args) {
        Agent.main(Launcher.POLYMC, args);
    }
}
