#![allow(unexpected_cfgs)]
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    metadata::{
        create_master_edition_v3, create_metadata_accounts_v3,
        mpl_token_metadata::types::{DataV2, Creator, Collection}, 
        mpl_token_metadata::instructions::{VerifyCollection as VerifyCollectionIx, SignMetadata},
        CreateMasterEditionV3, CreateMetadataAccountsV3,
        Metadata, MetadataAccount, MasterEditionAccount,
        update_metadata_accounts_v2,
        UpdateMetadataAccountsV2,
    },
    token::{mint_to, Mint, MintTo, Token, TokenAccount},
};
use anchor_spl::token_interface::{self, Token2022, TokenAccount as Token2022Account, TransferChecked, Mint as Mint2022};
declare_id!("Dc9djSSEyDy816ZwVVjYEtdR5TSoSR2SN34qsrB81yCz");

pub const SELLER_FEE_BASIS_POINTS: u16 = 500; // 5%
pub const COMPOUND_INTERVAL: i64 = 60*60*8; // 8 hours in seconds
pub const MAX_LEVEL: u8 = 10;
pub const FINAL_STEP_REQUIREMENT: u32 = 10;

#[program]
pub mod universe {
    use super::*;

    pub fn create_collection(
        ctx: Context<CreateCollection>,
        name: String,
        symbol: String,
        uri: String,
        creator: Pubkey,
    ) -> Result<()> {
        let seeds = &["auth".as_bytes(), &[ctx.bumps.collection_authority]];
        let signer_seeds = &[&seeds[..]];
        
        // Create mint account
        let cpi_context = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.token_account.to_account_info(),
                authority: ctx.accounts.collection_authority.to_account_info(),
            },
            signer_seeds,
        );

        mint_to(cpi_context, 1)?;

        // Create metadata account
        let metadata_accounts = CreateMetadataAccountsV3 {
            metadata: ctx.accounts.metadata.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(),
            mint_authority: ctx.accounts.collection_authority.to_account_info(),
            payer: ctx.accounts.payer.to_account_info(),
            update_authority: ctx.accounts.collection_authority.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };

        let data_v2 = DataV2 {
            name,
            symbol,
            uri,
            seller_fee_basis_points: SELLER_FEE_BASIS_POINTS,
            creators: Some(vec![
                Creator {
                    address: creator,
                    verified: false,
                    share: 100,
                }
            ]),
            collection: None,
            uses: None,
        };

        create_metadata_accounts_v3(
            CpiContext::new_with_signer(
                ctx.accounts.token_metadata_program.to_account_info(),
                metadata_accounts,
                signer_seeds,
            ),
            data_v2,
            true,  // is_mutable
            true,  // update_authority_is_signer
            None,  // collection_details
        )?;

        // Create master edition
        let master_edition_accounts = CreateMasterEditionV3 {
            edition: ctx.accounts.master_edition_account.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(),
            update_authority: ctx.accounts.collection_authority.to_account_info(),
            mint_authority: ctx.accounts.collection_authority.to_account_info(),
            metadata: ctx.accounts.metadata.to_account_info(),
            payer: ctx.accounts.payer.to_account_info(),
            token_program: ctx.accounts.token_program.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };

        create_master_edition_v3(
            CpiContext::new_with_signer(
                ctx.accounts.token_metadata_program.to_account_info(),
                master_edition_accounts,
                signer_seeds,
            ),
            Some(0),
        )?;

        // Verify creator
        let verify_creator_ix = SignMetadata {
            metadata: ctx.accounts.metadata.key(),
            creator: ctx.accounts.creator.key(),
        };

        anchor_lang::solana_program::program::invoke(
            &verify_creator_ix.instruction(),
            &[
                ctx.accounts.metadata.to_account_info(),
                ctx.accounts.creator.to_account_info(),
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.rent.to_account_info(),
            ],
        )?;

        Ok(())
    }

    pub fn mint_nft(
        ctx: Context<MintNFT>,
        name: String,
        symbol: String,
        uri: String,
        creator: Pubkey,
        staking_amount: u64,
    ) -> Result<()> {
        // Add validation for minimum staking amount
        require!(
            staking_amount >= 1000,
            CustomError::InsufficientStakingAmount
        );

        // Transfer UNIV tokens to pool
        let cpi_accounts = TransferChecked {
            from: ctx.accounts.user_univ_token_account.to_account_info(),
            to: ctx.accounts.pool_token_account.to_account_info(),
            mint: ctx.accounts.univ_mint.to_account_info(),
            authority: ctx.accounts.payer.to_account_info(),
        };

        let cpi_program = ctx.accounts.token_2022_program.to_account_info();
        let cpi_context = CpiContext::new(
            cpi_program,
            cpi_accounts
        );
        token_interface::transfer_checked(cpi_context, staking_amount*10u64.pow(9), 9)?;

        // Create mint account
        let seeds = &["nft_auth".as_bytes(), &[ctx.bumps.nft_authority]];
        let signer_seeds = &[&seeds[..]];
        let cpi_context = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.token_account.to_account_info(),
                authority: ctx.accounts.nft_authority.to_account_info(),
            },
            signer_seeds,
        );

        mint_to(cpi_context, 1)?;

        // Create metadata account
        let metadata_accounts = CreateMetadataAccountsV3 {
            metadata: ctx.accounts.metadata.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(),
            mint_authority: ctx.accounts.nft_authority.to_account_info(),
            payer: ctx.accounts.payer.to_account_info(),
            update_authority: ctx.accounts.nft_authority.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };

        let data_v2 = DataV2 {
            name,
            symbol,
            uri,
            seller_fee_basis_points: SELLER_FEE_BASIS_POINTS,
            creators: Some(vec![
                Creator {
                    address: creator,
                    verified: false,
                    share: 100,
                }
            ]),
            collection: Some(Collection {
                verified: false,
                key: ctx.accounts.collection_mint.key(),
            }),
            uses: None,
        };

        create_metadata_accounts_v3(
            CpiContext::new_with_signer(
                ctx.accounts.token_metadata_program.to_account_info(),
                metadata_accounts,
                signer_seeds,
            ),
            data_v2,
            true,  // is_mutable
            true,  // update_authority_is_signer
            None,  // collection_details
        )?;

        // Create master edition
        let master_edition_accounts = CreateMasterEditionV3 {
            edition: ctx.accounts.master_edition.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(),
            update_authority: ctx.accounts.nft_authority.to_account_info(),
            mint_authority: ctx.accounts.nft_authority.to_account_info(),
            metadata: ctx.accounts.metadata.to_account_info(),
            payer: ctx.accounts.payer.to_account_info(),
            token_program: ctx.accounts.token_program.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };

        create_master_edition_v3(
            CpiContext::new_with_signer(
                ctx.accounts.token_metadata_program.to_account_info(),
                master_edition_accounts,
                signer_seeds,
            ),
            Some(0),
        )?;

        // Update NFT state with dynamic staking amount
        let nft_state = &mut ctx.accounts.nft_state;
        nft_state.mint = ctx.accounts.mint.key();
        nft_state.level = 1;
        nft_state.step = 0;
        nft_state.staking_amount = staking_amount*10u64.pow(9);
        nft_state.last_time = Clock::get()?.unix_timestamp;
        nft_state.bump = ctx.bumps.nft_state;

        // Verify creator
        let verify_creator_ix = SignMetadata {
            metadata: ctx.accounts.metadata.key(),
            creator: ctx.accounts.creator.key(),
        };

        anchor_lang::solana_program::program::invoke(
            &verify_creator_ix.instruction(),
            &[
                ctx.accounts.metadata.to_account_info(),
                ctx.accounts.creator.to_account_info(),
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.rent.to_account_info(),
            ],
        )?;

        // Verify collection
        let collection_seeds = &["auth".as_bytes(), &[ctx.bumps.collection_authority]];
        let collection_signer_seeds = &[&collection_seeds[..]];

        let verify_collection_accounts = VerifyCollectionIx {
            metadata: ctx.accounts.metadata.key(),
            collection_authority: ctx.accounts.collection_authority.key(),
            payer: ctx.accounts.payer.key(),
            collection_mint: ctx.accounts.collection_mint.key(),
            collection: ctx.accounts.collection_metadata.key(),
            collection_master_edition_account: ctx.accounts.collection_master_edition.key(),
            collection_authority_record: None,
        };

        anchor_lang::solana_program::program::invoke_signed(
            &verify_collection_accounts.instruction(),
            &[
                ctx.accounts.metadata.to_account_info(),
                ctx.accounts.collection_authority.to_account_info(),
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.collection_mint.to_account_info(),
                ctx.accounts.collection_metadata.to_account_info(),
                ctx.accounts.collection_master_edition.to_account_info(),
                ctx.accounts.token_metadata_program.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.rent.to_account_info(),
            ],
            collection_signer_seeds,
        )?;

        Ok(())
    }

    pub fn initialize_pool(ctx: Context<InitializePool>) -> Result<()> {
        let pool_state = &mut ctx.accounts.pool_state;
        
        pool_state.pool_authority = ctx.accounts.pool_authority.key();
        pool_state.token_mint = ctx.accounts.token_mint.key();
        pool_state.pool_token_account = ctx.accounts.pool_token_account.key();
        pool_state.authority_bump = ctx.bumps.pool_authority;
        pool_state.state_bump = ctx.bumps.pool_state;
        
        Ok(())
    }

    pub fn reward_tokens(ctx: Context<RewardTokens>) -> Result<()> {
        let nft_state = &mut ctx.accounts.nft_state;
        let current_time = Clock::get()?.unix_timestamp;

        // Check time interval
        require!(
            current_time >= nft_state.last_time + COMPOUND_INTERVAL,
            CustomError::CompoundTooEarly
        );

        // Calculate reward amount based on level
        let base_amount = (nft_state.staking_amount / 10u64.pow(9)) as u64; // Remove decimals
        let reward_numerator = if nft_state.level == MAX_LEVEL {
            14 // Special case for level 10: 14/3%
        } else {
            (nft_state.level as u64) + 3 // Levels 1-9: (level + 3)/3%
        };
        let reward_amount = (base_amount * reward_numerator / 300) * 10u64.pow(9);

        // Create the CPI context for transferring tokens
        let cpi_accounts = TransferChecked {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            mint: ctx.accounts.token_mint.to_account_info(),
            authority: ctx.accounts.pool_authority.to_account_info(),
        };

        let cpi_program = ctx.accounts.token_2022_program.to_account_info();
        
        // Transfer reward tokens to the user
        token_interface::transfer_checked(
            CpiContext::new_with_signer(
                cpi_program,
                cpi_accounts,
                &[&[
                    b"pool_auth",
                    ctx.accounts.token_mint.to_account_info().key().as_ref(),
                    &[ctx.accounts.pool_state.authority_bump],
                ][..]],
            ),
            reward_amount,
            9
        )?;

        // Update last reward time
        nft_state.last_time = current_time;

        Ok(())
    }

    pub fn compound_nft(
        ctx: Context<CompoundNft>,
        new_uri: String,
    ) -> Result<()> {
        let nft_state = &mut ctx.accounts.nft_state;
        let current_time = Clock::get()?.unix_timestamp;

        // Check time interval
        require!(
            current_time >= nft_state.last_time + COMPOUND_INTERVAL,
            CustomError::CompoundTooEarly
        );

        // Check if NFT is already max level
        require!(
            nft_state.level < MAX_LEVEL,  // Can't compound at level 10
            CustomError::MaxLevelReached
        );

        // Store current level before updating
        let current_level = nft_state.level;

        // Calculate amount increase based on current level (1-9)
        let base_amount = (nft_state.staking_amount / 10u64.pow(9)) as u64; // Remove decimals
        let increase_numerator = current_level as u64 + 3; // Levels 1-9: 4,5,6,7,8,9,10,11,12
        let increase_amount = (base_amount * increase_numerator / 300) * 10u64.pow(9);
        nft_state.staking_amount += increase_amount;

        // Increase step
        nft_state.step += 1;

        // Level up logic
        if nft_state.level == 9 {
            // Special case for level 9
            if nft_state.step == FINAL_STEP_REQUIREMENT {
                nft_state.level = MAX_LEVEL;
                nft_state.step = 0;
            }
        } else if nft_state.step as u8 == nft_state.level {
            // Normal level up
            nft_state.level += 1;
            nft_state.step = 0;
        }

        // Update last compound time
        nft_state.last_time = current_time;

        // Update NFT URI
        let seeds = &["nft_auth".as_bytes(), &[ctx.bumps.nft_authority]];
        let signer_seeds = &[&seeds[..]];

        let cpi_context = CpiContext::new_with_signer(
            ctx.accounts.token_metadata_program.to_account_info(),
            UpdateMetadataAccountsV2 {
                metadata: ctx.accounts.metadata.to_account_info(),
                update_authority: ctx.accounts.nft_authority.to_account_info(),
            },
            signer_seeds,
        );

        let original_data = DataV2 {
            name: ctx.accounts.metadata.name.clone(),
            symbol: ctx.accounts.metadata.symbol.clone(),
            uri: ctx.accounts.metadata.uri.clone(),
            seller_fee_basis_points: ctx.accounts.metadata.seller_fee_basis_points,
            creators: ctx.accounts.metadata.creators.clone(),
            collection: ctx.accounts.metadata.collection.clone(),
            uses: ctx.accounts.metadata.uses.clone(),
        };

        let new_metadata = DataV2 {
            uri: new_uri,
            ..original_data
        };

        update_metadata_accounts_v2(
            cpi_context,
            None,
            Some(new_metadata),
            None,
            None,
        )?;

        Ok(())
    }
}

#[derive(Accounts)]
pub struct CreateCollection<'info> {
    #[account(
        seeds = [b"auth"],
        bump,
    )]
    /// CHECK: This is not dangerous because we will implement strict usage to this account
    pub collection_authority: AccountInfo<'info>,

    #[account(mut)]
    pub mint: Account<'info, Mint>,
    
    pub token_program: Program<'info, Token>,

    /// CHECK: Validate address by deriving pda
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    #[account(mut)]
    pub token_account: Account<'info, TokenAccount>,

    pub token_metadata_program: Program<'info, Metadata>,

    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: Validate address by deriving pda
    #[account(mut)]
    pub master_edition_account: UncheckedAccount<'info>,
    
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,

    /// CHECK: This is not dangerous because Metaplex program will check them for us
    #[account(mut, signer)]
    pub creator: AccountInfo<'info>,
}

#[derive(Accounts)]
pub struct MintNFT<'info> {

    #[account(mut)]
    pub mint: Account<'info, Mint>,
    #[account(mut)]
    pub token_account: Account<'info, TokenAccount>,

    #[account(
        seeds = [b"nft_auth"],
        bump,
    )]
    /// CHECK: This is not dangerous because we will implement strict usage to this account
    pub nft_authority: AccountInfo<'info>,

    #[account(mut)]
    pub collection_mint: Account<'info, Mint>,

    /// CHECK: Validate address by deriving pda    
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Validate address by deriving pda
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub payer: Signer<'info>,

    // Pool accounts
    #[account(
        seeds = [b"pool_state", univ_mint.to_account_info().key().as_ref()],
        bump,
    )]
    pub pool_state: Account<'info, PoolState>,

    #[account(
        seeds = [b"pool_auth", univ_mint.to_account_info().key().as_ref()],
        bump = pool_state.authority_bump,
    )]
    /// CHECK: PDA that will be the authority for the pool
    pub pool_authority: AccountInfo<'info>,

    #[account(
        mut,
        constraint = pool_token_account.to_account_info().key() == pool_state.pool_token_account
    )]
    pub pool_token_account: InterfaceAccount<'info, Token2022Account>,

    // UNIV token accounts
    pub univ_mint: InterfaceAccount<'info, Mint2022>,
    #[account(mut)]
    pub user_univ_token_account: InterfaceAccount<'info, Token2022Account>,

    pub token_program: Program<'info, Token>,
    pub token_2022_program: Program<'info, Token2022>,

    /// CHECK: This is not dangerous because we don't read or write from this account
    pub token_metadata_program: Program<'info, Metadata>,

    /// CHECK: This is not dangerous because we don't read or write from this account
    pub system_program: Program<'info, System>,

    /// CHECK: This is not dangerous because we don't read or write from this account
    pub rent: Sysvar<'info, Rent>,

    #[account(
        init,
        payer = payer,
        space = 8 + NftState::INIT_SPACE,
        seeds = [b"nft_state", mint.key().as_ref()],
        bump
    )]
    pub nft_state: Account<'info, NftState>,

    /// CHECK: This is not dangerous because Metaplex program will check them for us
    #[account(mut, signer)]
    pub creator: AccountInfo<'info>,

    #[account(
        mut,
        seeds = [b"auth"],
        bump,
    )]
    /// CHECK: Collection authority PDA
    pub collection_authority: AccountInfo<'info>,

    /// CHECK: This is not dangerous because Metaplex program will check them for us
    #[account(mut)]
    pub collection_metadata: Account<'info, MetadataAccount>,

    /// CHECK: This is not dangerous because Metaplex program will check them for us
    #[account(mut)]
    pub collection_master_edition: Account<'info, MasterEditionAccount>,
}
#[derive(Accounts)]
pub struct InitializePool<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    ///CHECK: Token-2022 mint account
    pub token_mint: InterfaceAccount<'info, Mint2022>,

    #[account(
        seeds = [b"pool_auth", token_mint.to_account_info().key().as_ref()],
        bump,
    )]
    /// CHECK: PDA that will be the authority for the pool
    pub pool_authority: AccountInfo<'info>,

    /// CHECK: Pool's token account to store tokens
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = token_mint,
        associated_token::authority = pool_authority,
    )]
    pub pool_token_account: InterfaceAccount<'info, Token2022Account>,
    
    #[account(
        init,
        payer = payer,
        space = 8 + PoolState::INIT_SPACE,
        seeds = [b"pool_state", token_mint.to_account_info().key().as_ref()],
        bump
    )]
    pub pool_state: Account<'info, PoolState>,
    
    pub token_program: Program<'info, Token2022>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[account]
pub struct PoolState {
    pub pool_authority: Pubkey,
    pub token_mint: Pubkey,
    pub pool_token_account: Pubkey,
    pub authority_bump: u8,
    pub state_bump: u8,
}

impl PoolState {
    pub const INIT_SPACE: usize = 32 + 32 + 32 + 1 + 1; // pool_authority + token_mint + pool_token_account + authority_bump + state_bump
}

#[derive(Accounts)]
pub struct RewardTokens<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: Token-2022 mint account
    pub token_mint: InterfaceAccount<'info, Mint2022>,

    #[account(
        seeds = [b"pool_auth", token_mint.to_account_info().key().as_ref()],
        bump = pool_state.authority_bump,
    )]
    /// CHECK: PDA that will be the authority for the pool
    pub pool_authority: AccountInfo<'info>,

    #[account(
        seeds = [b"pool_state", token_mint.to_account_info().key().as_ref()],
        bump = pool_state.state_bump,
    )]
    pub pool_state: Account<'info, PoolState>,

    #[account(
        mut,
        constraint = pool_token_account.to_account_info().key() == pool_state.pool_token_account
    )]
    pub pool_token_account: InterfaceAccount<'info, Token2022Account>,

    #[account(mut)]
    pub user_token_account: InterfaceAccount<'info, Token2022Account>,

    // Add NFT state account
    #[account(
        mut,
        seeds = [b"nft_state", nft_mint.key().as_ref()],
        bump = nft_state.bump,
    )]
    pub nft_state: Account<'info, NftState>,

    // Add NFT mint account for reference
    pub nft_mint: Account<'info, Mint>,

    // Add NFT token account to verify ownership
    #[account(
        associated_token::mint = nft_mint,
        associated_token::authority = payer,
        constraint = nft_token_account.amount == 1 @ CustomError::NotNftOwner,
    )]
    pub nft_token_account: Account<'info, TokenAccount>,

    pub token_2022_program: Program<'info, Token2022>,
    pub system_program: Program<'info, System>,
}

#[account]
pub struct NftState {
    pub mint: Pubkey,            // NFT mint address
    pub level: u8,               // Current level
    pub step: u32,               // Current step
    pub staking_amount: u64,     // Amount staked
    pub last_time: i64,          // Last update timestamp
    pub bump: u8,                // PDA bump
}

impl NftState {
    pub const INIT_SPACE: usize = 32 + 1 + 4 + 8 + 8 + 1; // mint + level + step + staking_amount + last_time + bump

    pub fn get_nft_state_pda(mint: Pubkey, program_id: Pubkey) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[b"nft_state", mint.as_ref()],
            &program_id,
        )
    }
}

#[derive(Accounts)]
pub struct CompoundNft<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(
        mut,
        seeds = [b"nft_state", nft_mint.key().as_ref()],
        bump = nft_state.bump,
    )]
    pub nft_state: Account<'info, NftState>,

    // The NFT mint account
    pub nft_mint: Account<'info, Mint>,

    // The user's NFT token account
    #[account(
        associated_token::mint = nft_mint,
        associated_token::authority = payer,
        constraint = nft_token_account.amount == 1 @ CustomError::NotNftOwner,
    )]
    pub nft_token_account: Account<'info, TokenAccount>,

    // Additional accounts needed for URI update
    #[account(mut)]
    pub metadata: Account<'info, MetadataAccount>,

    #[account(
        seeds = [b"nft_auth"],
        bump,
    )]
    /// CHECK: This is not dangerous because we will implement strict usage to this account
    pub nft_authority: AccountInfo<'info>,

    pub token_metadata_program: Program<'info, Metadata>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[error_code]
pub enum CustomError {
    #[msg("Must wait 8 hours between compounds")]
    CompoundTooEarly,
    #[msg("NFT has reached maximum level")]
    MaxLevelReached,
    #[msg("Not the NFT owner")]
    NotNftOwner,
    #[msg("Staking amount must be at least 1000 UNIV")]
    InsufficientStakingAmount,
}