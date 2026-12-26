plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// 판 번호는 PC 판(Cargo.toml)과 따로. 안드로이드 시험판은 0.x
// 새 판을 올릴 땐 둘 다 올림. 앱은 판 번호(petCode)로 새 판을 앎.
// -PpetVersion=… -PpetCode=… 는 같은 코드로 판 번호만 다른 판을 만들 때(업데이트 시험)
val petVersion = (findProperty("petVersion") as String?) ?: "0.4.13"
val petCode = (findProperty("petCode") as String?)?.toInt() ?: 29

android {
    namespace = "kr.co.vaccorp.mypet"
    compileSdk = 35

    defaultConfig {
        applicationId = "kr.co.vaccorp.mypet"
        // 폴드5 는 안드로이드 13(API 33)으로 나옴 → 13 이상만. 다른 앱 위 창·알림 권한·앱 목록이 이 판 기준으로 단순해짐
        minSdk = 33
        targetSdk = 35
        versionCode = petCode
        versionName = petVersion
        // 홈 화면에 보이는 앱 이름(매니페스트 android:label)
        manifestPlaceholders["appLabel"] = "@string/app_name"
    }

    // 시험판 서명: CI 는 저장소 비밀의 시험판 전용 키(판마다 같은 키 → 폰에서 덮어 깔림).
    // 키 파일 자리·비밀번호는 CI 가 환경 변수로만 넘김(저장소에 키 없음). 없으면(로컬 빌드) 디버그 키.
    // 정식(스토어) 서명 키는 따로
    val testKey = System.getenv("ANDROID_TEST_KEYSTORE")?.takeIf { it.isNotBlank() && file(it).exists() }

    // 판 둘: side = 직접 까는 apk(알림 읽기 없음 — 플레이 프로텍트가 설치를 막지 않게), play = 플레이로 낼 판(알림 읽기 포함)
    // 두 판 모두 같은 시험판 고정 키로 서명(아래)
    flavorDimensions += "dist"
    productFlavors {
        create("side") {
            dimension = "dist"
            // 맥에서 만든 side 판(시험판 키 없음 → 디버그 키)은 이름을 따로: 폰에 깔린 CI 판(시험판 키)과 이름이 같으면
            // 서명이 달라 설치가 막힘. 둘이 나란히 깔리게 kr.co.vaccorp.mypet.mac · '아이콘펫 M'
            if (testKey == null) {
                applicationIdSuffix = ".mac"
                manifestPlaceholders["appLabel"] = "@string/app_name_mac"
            }
        }
        create("play") { dimension = "dist" }
    }

    signingConfigs {
        if (testKey != null) create("test") {
            storeFile = file(testKey)
            storeType = "pkcs12"
            storePassword = System.getenv("ANDROID_TEST_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ANDROID_TEST_KEY_ALIAS")
            keyPassword = System.getenv("ANDROID_TEST_KEYSTORE_PASSWORD")
        }
    }
    buildTypes {
        getByName("release") {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName(if (testKey != null) "test" else "debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        resources {
            excludes += setOf("/META-INF/**", "kotlin/**", "DebugProbesKt.bin")
        }
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }

    // 단위 시험은 한국어 글로 봄(0.4.4 화면 글 언어 — tr 이 폰 언어를 따름). 영어 글 시험은 I18n.force = "en"
    testOptions {
        unitTests.all { it.systemProperty("user.language", "ko"); it.systemProperty("user.country", "KR") }
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    // AndroidX 를 쓰지 않음(앱 크기·메모리). 단위 시험만 JUnit 과 진짜 org.json(안드로이드 것은 JVM 에서 빈 껍데기)
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
