# R8 rules for the release builds of the three apps. The libraries that come with their own rules
# (OkHttp, kotlinx-serialization, WorkManager, Play services, androidx.sqlite) need nothing here.

# JSch finds its ciphers, key exchanges, MACs and key types by class names in its configuration,
# including the ones in com.jcraft.jsch.bc that use Bouncy Castle.
-keep class com.jcraft.jsch.** { *; }
-dontwarn com.jcraft.jsch.**

# Bouncy Castle is called directly by the JSch classes kept above, so R8 keeps what they use. Parts
# that are never used refer to classes that Android does not have.
-dontwarn org.bouncycastle.**

# Optional dependencies of JSch and commons-net that are not on Android: logging, Kerberos, JNA.
-dontwarn org.apache.logging.log4j.**
-dontwarn org.slf4j.**
-dontwarn org.ietf.jgss.**
-dontwarn com.sun.jna.**
-dontwarn org.newsclub.net.unix.**
-dontwarn javax.naming.**
