# kotlinx.serialization：保留 @Serializable 生成的序列化器
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**
-keepclassmembers class kotlinx.serialization.json.** { *** Companion; }
-keepclasseswithmembers class kotlinx.serialization.json.** { kotlinx.serialization.KSerializer serializer(...); }
-keep,includedescriptorclasses class cn.wait.orbit.cmp.**$$serializer { *; }
-keepclassmembers class cn.wait.orbit.cmp.** { *** Companion; }
-keepclasseswithmembers class cn.wait.orbit.cmp.** { kotlinx.serialization.KSerializer serializer(...); }
