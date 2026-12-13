package cn.wait.orbit.cmp.core.net

import io.ktor.client.HttpClient

/** 平台 HTTP 客户端（Android=OkHttp / Desktop=CIO / iOS=Darwin）。 */
expect fun createHttpClient(): HttpClient
