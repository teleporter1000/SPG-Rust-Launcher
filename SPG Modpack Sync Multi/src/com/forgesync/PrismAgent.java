package com.forgesync;

import java.lang.instrument.Instrumentation;

/** Punto de entrada del jar para Prism Launcher. */
public final class PrismAgent {
    private PrismAgent() {}

    public static void premain(String args, Instrumentation inst) {
        Agent.premain(Launcher.PRISM);
    }

    public static void main(String[] args) {
        Agent.main(Launcher.PRISM, args);
    }
}
