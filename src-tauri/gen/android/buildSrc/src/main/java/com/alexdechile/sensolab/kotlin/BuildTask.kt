import java.io.File
import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.TaskAction

open class BuildTask : DefaultTask() {
    @Input
    var rootDirRel: String? = null
    @Input
    var target: String? = null
    @Input
    var release: Boolean? = null

    @TaskAction
    fun assemble() {
        val rootDirRel = rootDirRel ?: throw GradleException("rootDirRel cannot be null")
        val target = target ?: throw GradleException("target cannot be null")
        @Suppress("UNUSED_VARIABLE")
        val release = release ?: throw GradleException("release cannot be null")

        // When the native library is already present (e.g. built by `tauri android build`
        // before gradle runs), skip recompiling. Re-invoking the tauri CLI from inside
        // gradle would recurse (gradle -> tauri -> gradle) and hang the build.
        val abi = when (target) {
            "aarch64" -> "arm64-v8a"
            "armv7" -> "armeabi-v7a"
            "i686" -> "x86"
            "x86_64" -> "x86_64"
            else -> null
        }
        if (abi != null) {
            val abiDir = File(project.projectDir, "app/src/main/jniLibs/$abi")
            val hasLib = abiDir.exists() && abiDir.listFiles()?.any { it.name.endsWith(".so") } == true
            if (hasLib) {
                project.logger.lifecycle(
                    "Skipping Rust build for target '$target': native lib already present in ${abiDir.absolutePath}"
                )
                return
            }
        }

        throw GradleException(
            "Native library for target '$target' is missing and cannot be built from gradle. " +
                "Run `tauri android build` (or `tauri android dev`) from the project root first."
        )
    }
}
