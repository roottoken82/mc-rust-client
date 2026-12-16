package dev.vesper.forge;

import net.minecraftforge.api.distmarker.Dist;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;
import net.minecraftforge.fml.loading.FMLEnvironment;

/**
 * Forge 1.21.1 entrypoint. Client-only wiring lives in {@link VesperForgeClient}
 * so the class is only loaded on the physical client.
 */
@Mod(VesperForge.MOD_ID)
public final class VesperForge {
    public static final String MOD_ID = "vesper";

    public VesperForge(FMLJavaModLoadingContext context) {
        if (FMLEnvironment.dist == Dist.CLIENT) {
            VesperForgeClient.init(context.getModEventBus());
        }
    }
}
