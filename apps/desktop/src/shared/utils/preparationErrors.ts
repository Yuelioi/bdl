import blockingCodes from '../../../../../crates/bdl-tauri/src/preparation-blocking-codes.json'

export const videoUnavailable = 'bdl.parse.video_unavailable'
export const blocksPreparation = (code: string) => blockingCodes.includes(code)
