export type DataPoint = { value: number; timestamp: number }

export type StatsSnapshot = {
  generatedAt: number
  summary: {
    clientLatency: number | null
    gatewayLatency: number | null
    restLatency: number | null
    uptimeSeconds: number
    sessionAgeSeconds: number
    gatewayReconnects: number
  }
  clientLatency: DataPoint[]
  gatewayLatency: DataPoint[]
  restLatency: DataPoint[]
  eventsReceived: DataPoint[]
  errors: DataPoint[]
  rateLimitHits: DataPoint[]
}
