export type DataPoint = { value: number; timestamp: number }

const now = Date.now()

function history(values: number[]): DataPoint[] {
  return values.map((value, index) => ({ value, timestamp: now - (values.length - 1 - index) * 60 * 60 * 1000 }))
}

export const gatewayLatency = history([44, 48, 45, 51, 49, 62, 57, 54, 68, 61, 59, 73, 66, 63, 58, 52, 55, 47, 44, 49, 46, 43, 45, 42])
export const restLatency = history([112, 121, 118, 125, 119, 134, 128, 123, 146, 139, 131, 155, 142, 137, 129, 124, 126, 119, 115, 122, 117, 114, 120, 118])
export const clientLatency = history([69, 72, 71, 78, 74, 88, 82, 79, 93, 86, 81, 97, 89, 84, 80, 76, 79, 72, 70, 75, 71, 69, 74, 73])
